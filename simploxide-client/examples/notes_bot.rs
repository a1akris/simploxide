//! The example expects that SimpleX-CLI(`simplex-chat` binary) is installed locally on the system
//! and is available via `$PATH` or at the `simploxide/simploxide-client` directory(you can symlink
//! it there)
//!
//! To compile this example pass the --features flag like this:
//! `cargo run --example notes_bot --features cli`
//!
//! ----
//!
//! A note-taking bot demonstrating the `commands!` macro with typed command arguments, access levels,
//! feature gates, and menus that change together with the user's permissions.

use simploxide_client::{
    command_dispatch::{CmdExec, FromArgs, FromCtx},
    prelude::*,
    ws::{self, ClientResult},
};

use std::{
    cmp::Reverse,
    collections::HashMap,
    error::Error,
    fmt,
    num::NonZeroUsize,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
};

simploxide_client::commands! {
    ctx: CmdCtx<'ctx>,
    filter: Permissions,
    error: ws::ClientError,

    cmd "help" |> help {}

    cmd "register" gate(guest) (menu) |> register { desc: "Create your account" }
    cmd "register" |> already_registered {}
    cmd "deregister" [user] (menu) |> deregister { desc: "Remove your account" }

    cmd "notes" [user] (menu: "Notes") |> list_notes { desc: "List your notes" }
    cmd "add" [user] (menu: "Notes") |> add_note {
        desc: "Add a note",
        usage: "/add <name> <text>\n/add \"<name with spaces>\" <text>",
        arg_hint: "<name> <text>",
    }
    cmd "search" [user] gate(beta_on) (menu: "Notes") |> search_notes {
        desc: "Search notes (beta)",
        usage: "/search <query>",
        arg_hint: "<query>",
    }
    cmd "clear" [user] (menu: "Notes") |> clear_notes { desc: "Delete all notes" }

    cmd "promote" [user] (menu: "Access") |> promote { desc: "Raise your access level" }
    cmd "demote" [admin] (menu: "Access") |> demote { desc: "Lower your access level" }

    cmd "users" [admin] (menu: "Admin") |> list_users { desc: "List registered users" }
    cmd "grant" [admin] (menu: "Admin") |> grant {
        desc: "Grant admin access",
        usage: "/grant <contact_id>",
        arg_hint: "<contact_id>",
    }
    cmd "revoke" [admin] (menu: "Admin") |> revoke {
        desc: "Revoke admin access",
        usage: "/revoke <contact_id>",
        arg_hint: "<contact_id>",
    }
    cmd "enable_beta" [operator] gate(beta_off) (menu: "Admin") |> enable_beta {
        desc: "Enable beta features",
    }
    cmd "disable_beta" [operator] gate(beta_on) (menu: "Admin") |> disable_beta {
        desc: "Disable beta features",
    }

    // A tappable command in a message ends at the first space, so commands sent by the bot carry
    // their argument in the name: `/read_1`, `/grant_42`.
    prefix "read_" [user] |> read_note { usage: "/read_<number>" }
    prefix "delete_" [user] |> delete_note { usage: "/delete_<number>" }
    prefix "pin_" [user] gate(beta_on) |> pin_note { usage: "/pin_<number>" }
    prefix "grant_" [admin] |> grant { usage: "/grant_<contact_id>" }
    prefix "revoke_" [admin] |> revoke { usage: "/revoke_<contact_id>" }
}

const HELP: &str = "\
/register - create your account
/deregister - remove your account and all notes
/notes - list your notes
/add <name> <text> - save a note
/add \"<name with spaces>\" <text> - save a note with a long name
/read_<number> - show a note
/delete_<number> - delete a note
/clear - delete all notes
/help - show this message";

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let (bot, events, mut cli) = ws::BotBuilder::new("NoteBot", 5225)
        .db_prefix("test_db/bot")
        .auto_accept_with("👋 Hi! I'm NoteBot. Send /register to get started.")
        .launch()
        .await?;

    let address = bot.address().await?;
    println!("Bot address: {address}");

    // New contacts see this menu until they register and get a personal one
    let default_menu = Commands::menu(&Permissions::default());
    bot.update_preferences(move |prefs| prefs.commands = default_menu)
        .await?;

    let app = App {
        bot,
        state: Arc::default(),
    };

    events
        .into_dispatcher(app)
        .on(new_msgs)
        .on_error(skip_bad_responses)
        .dispatch()
        .await
        .result?;

    cli.kill().await?;
    Ok(())
}

async fn new_msgs(ev: Arc<NewChatItems>, app: App) -> ClientResult {
    for (chat, msg, content) in ev.chat_items.filter_messages() {
        let (Some(contact), Some(text)) = (chat.direct(), content.text()) else {
            continue;
        };

        let ctx = CmdCtx {
            app: &app,
            contact,
            msg: msg.into(),
        };

        let reply = match Commands::dispatch(text.trim(), &ctx).await {
            CmdExec::Ran(Ok(())) => continue,
            CmdExec::Ran(Err(e)) => format!("⚠️ {e}"),
            CmdExec::Unmatched => "Unknown command. Try /help.".to_owned(),
            CmdExec::Denied { cmd_name } => format!("🚫 /{cmd_name}: permission denied."),
            CmdExec::InvalidArg { cmd_name, error } => {
                let usage = Commands::usage(cmd_name, &Permissions::from_ctx(&ctx));
                format!("❌ {error}\n\n{}", usage.unwrap_or_default())
            }
        };

        if let Err(e) = ctx.reply(reply).await {
            eprintln!("Failed to reply to contact {contact}: {e}");
        }
    }

    Ok(())
}

// ---- Contexts ----

#[derive(Clone)]
struct App {
    bot: ws::Bot,
    state: Arc<State>,
}

impl App {
    /// Shows the contact only those commands that are currently available to them.
    async fn sync_menu(&self, contact: ContactId) -> ClientResult<()> {
        let menu = Commands::menu(&self.state.permissions(contact));

        self.bot
            .tweak_preferences_for_contact(contact, move |prefs| prefs.commands = menu)
            .await?;

        Ok(())
    }

    async fn sync_all_menus(&self) -> ClientResult<()> {
        let users = self.state.users();
        let updates = users
            .into_iter()
            .map(|(contact, _)| self.sync_menu(contact));

        futures::future::try_join_all(updates).await?;
        Ok(())
    }
}

struct CmdCtx<'a> {
    app: &'a App,
    contact: ContactId,
    msg: MessageId,
}

impl CmdCtx<'_> {
    async fn reply(&self, text: impl Into<String>) -> ClientResult<()> {
        self.app
            .bot
            .send_msg(self.contact, text.into())
            .reply_to(self.msg)
            .await?;

        Ok(())
    }

    fn notebook<T>(&self, f: impl FnOnce(&mut Notebook) -> T) -> T {
        self.app.state.notebook(self.contact, f)
    }
}

// ---- Permissions ----

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Access {
    User,
    Admin,
    Operator,
}

impl Access {
    fn raised(self) -> Option<Self> {
        match self {
            Self::User => Some(Self::Admin),
            Self::Admin => Some(Self::Operator),
            Self::Operator => None,
        }
    }

    fn lowered(self) -> Option<Self> {
        match self {
            Self::User => None,
            Self::Admin => Some(Self::User),
            Self::Operator => Some(Self::Admin),
        }
    }
}

/// Everything the predicates need to decide whether a command is available.
#[derive(Default)]
struct Permissions {
    access: Option<Access>,
    beta: bool,
}

impl FromCtx<CmdCtx<'_>> for Permissions {
    fn from_ctx(ctx: &CmdCtx<'_>) -> Self {
        ctx.app.state.permissions(ctx.contact)
    }
}

// `None` is less than any access level so unregistered contacts never pass these checks

fn guest(p: &Permissions) -> bool {
    p.access.is_none()
}

fn user(p: &Permissions) -> bool {
    p.access >= Some(Access::User)
}

fn admin(p: &Permissions) -> bool {
    p.access >= Some(Access::Admin)
}

fn operator(p: &Permissions) -> bool {
    p.access >= Some(Access::Operator)
}

fn beta_on(p: &Permissions) -> bool {
    p.beta
}

fn beta_off(p: &Permissions) -> bool {
    !p.beta
}

// ---- Account commands ----

async fn help(ctx: &CmdCtx<'_>) -> ClientResult<()> {
    ctx.reply(HELP).await
}

async fn register(ctx: &CmdCtx<'_>) -> ClientResult<()> {
    ctx.app.state.register(ctx.contact);
    ctx.app.sync_menu(ctx.contact).await?;
    ctx.reply("✅ Registered! Try /add <name> <text> to save your first note.")
        .await
}

async fn already_registered(ctx: &CmdCtx<'_>) -> ClientResult<()> {
    ctx.reply("You're already registered.").await
}

async fn deregister(ctx: &CmdCtx<'_>) -> ClientResult<()> {
    ctx.app.state.deregister(ctx.contact);
    ctx.app.sync_menu(ctx.contact).await?;
    ctx.reply("Account removed. Use /register to start fresh.")
        .await
}

// ---- Note commands ----

async fn list_notes(ctx: &CmdCtx<'_>) -> ClientResult<()> {
    let list = ctx.notebook(|notes| notes.list(|_| true));

    if list.is_empty() {
        ctx.reply("No notes yet. Use /add <name> <text>.").await
    } else {
        ctx.reply(list).await
    }
}

async fn search_notes(query: &str, ctx: &CmdCtx<'_>) -> ClientResult<()> {
    let list = ctx.notebook(|notes| notes.list(|note| note.contains(query)));

    if list.is_empty() {
        ctx.reply(format!("No notes matching \"{query}\".")).await
    } else {
        ctx.reply(list).await
    }
}

async fn add_note(note: Note, ctx: &CmdCtx<'_>) -> ClientResult<()> {
    let name = note.name.clone();
    let action = match ctx.notebook(|notes| notes.insert(note)) {
        Some(_) => "updated",
        None => "saved",
    };

    ctx.reply(format!("✅ Note \"{name}\" {action}.")).await
}

async fn read_note(number: NoteNumber, ctx: &CmdCtx<'_>) -> ClientResult<()> {
    let text = ctx.notebook(|notes| {
        notes
            .get(number)
            .map(|note| format!("*{}*\n\n{}", note.name, note.text))
    });

    ctx.reply(text.unwrap_or_else(|| number.not_found())).await
}

async fn delete_note(number: NoteNumber, ctx: &CmdCtx<'_>) -> ClientResult<()> {
    match ctx.notebook(|notes| notes.remove(number)) {
        Some(note) => {
            ctx.reply(format!("🗑 Note \"{}\" deleted.", note.name))
                .await
        }
        None => ctx.reply(number.not_found()).await,
    }
}

async fn pin_note(number: NoteNumber, ctx: &CmdCtx<'_>) -> ClientResult<()> {
    if ctx.notebook(|notes| notes.pin(number)) {
        ctx.reply(format!("📌 Note #{number} moved to the top."))
            .await
    } else {
        ctx.reply(number.not_found()).await
    }
}

async fn clear_notes(ctx: &CmdCtx<'_>) -> ClientResult<()> {
    ctx.notebook(Notebook::clear);
    ctx.reply("🗑 All notes deleted.").await
}

// ---- Access commands ----

async fn promote(ctx: &CmdCtx<'_>) -> ClientResult<()> {
    match ctx.app.state.update_access(ctx.contact, Access::raised) {
        Some(access) => {
            ctx.app.sync_menu(ctx.contact).await?;
            ctx.reply(format!("⬆️ You are now {access:?}.")).await
        }
        None => ctx.reply("Already at the highest level.").await,
    }
}

async fn demote(ctx: &CmdCtx<'_>) -> ClientResult<()> {
    match ctx.app.state.update_access(ctx.contact, Access::lowered) {
        Some(access) => {
            ctx.app.sync_menu(ctx.contact).await?;
            ctx.reply(format!("⬇️ You are now {access:?}.")).await
        }
        None => ctx.reply("Already at the lowest level.").await,
    }
}

async fn grant(target: Target, ctx: &CmdCtx<'_>) -> ClientResult<()> {
    set_access(target, Access::Admin, ctx).await
}

async fn revoke(target: Target, ctx: &CmdCtx<'_>) -> ClientResult<()> {
    set_access(target, Access::User, ctx).await
}

async fn set_access(Target(contact): Target, access: Access, ctx: &CmdCtx<'_>) -> ClientResult<()> {
    let updated = ctx.app.state.update_access(contact, |current| {
        (current != Access::Operator).then_some(access)
    });

    if updated.is_none() {
        return ctx
            .reply("This contact is not registered or is an operator.")
            .await;
    }

    ctx.app.sync_menu(contact).await?;
    ctx.reply(format!("✅ Contact {contact} is now {access:?}."))
        .await
}

async fn list_users(ctx: &CmdCtx<'_>) -> ClientResult<()> {
    let mut users = ctx.app.state.users();
    users.sort_by_key(|&(_, access)| Reverse(access));

    let list: Vec<_> = users
        .into_iter()
        .map(|(contact, access)| match access {
            Access::User => format!("{contact}: User  /grant_{contact}"),
            Access::Admin => format!("{contact}: Admin  /revoke_{contact}"),
            Access::Operator => format!("{contact}: Operator"),
        })
        .collect();

    ctx.reply(list.join("\n")).await
}

async fn enable_beta(ctx: &CmdCtx<'_>) -> ClientResult<()> {
    ctx.app.state.set_beta(true);
    ctx.app.sync_all_menus().await?;
    ctx.reply("🧪 Beta features enabled: /search <query>, /pin_<number>.")
        .await
}

async fn disable_beta(ctx: &CmdCtx<'_>) -> ClientResult<()> {
    ctx.app.state.set_beta(false);
    ctx.app.sync_all_menus().await?;
    ctx.reply("Beta features disabled.").await
}

// ---- Command arguments ----

impl FromArgs for Note {
    type Err = &'static str;

    fn from_args(args: &str) -> Result<Self, Self::Err> {
        let (name, text) = match args.strip_prefix('"') {
            Some(rest) => rest
                .split_once('"')
                .ok_or("Unclosed quote in the note name.")?,
            None => args
                .split_once(char::is_whitespace)
                .ok_or("Expected a note name followed by a text.")?,
        };

        let (name, text) = (name.trim(), text.trim());

        if name.is_empty() || text.is_empty() {
            return Err("Note name and text cannot be empty.");
        }

        Ok(Self {
            name: name.to_owned(),
            text: text.to_owned(),
        })
    }
}

/// A position in the list of notes starting from 1.
#[derive(Clone, Copy)]
struct NoteNumber(NonZeroUsize);

impl NoteNumber {
    fn index(self) -> usize {
        self.0.get() - 1
    }

    fn not_found(self) -> String {
        format!("No note #{self}.")
    }
}

impl fmt::Display for NoteNumber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl FromArgs for NoteNumber {
    type Err = &'static str;

    fn from_args(args: &str) -> Result<Self, Self::Err> {
        args.parse()
            .map(Self)
            .map_err(|_| "Expected a positive note number.")
    }
}

/// A contact whose access level is being changed.
struct Target(ContactId);

impl FromArgs for Target {
    type Err = &'static str;

    fn from_args(args: &str) -> Result<Self, Self::Err> {
        args.parse()
            .map(Self)
            .map_err(|_| "Expected a numeric contact ID.")
    }
}

// ---- State ----

#[derive(Default)]
struct State {
    users: Mutex<HashMap<ContactId, Access>>,
    notebooks: Mutex<HashMap<ContactId, Notebook>>,
    beta: AtomicBool,
}

impl State {
    fn permissions(&self, contact: ContactId) -> Permissions {
        Permissions {
            access: self.users.lock().unwrap().get(&contact).copied(),
            beta: self.beta.load(Ordering::Relaxed),
        }
    }

    fn users(&self) -> Vec<(ContactId, Access)> {
        let users = self.users.lock().unwrap();
        users.iter().map(|(&id, &access)| (id, access)).collect()
    }

    fn register(&self, contact: ContactId) {
        let mut users = self.users.lock().unwrap();
        users.entry(contact).or_insert(Access::User);
    }

    fn deregister(&self, contact: ContactId) {
        self.users.lock().unwrap().remove(&contact);
        self.notebooks.lock().unwrap().remove(&contact);
    }

    /// Returns the new access level or `None` if it was left unchanged.
    fn update_access(
        &self,
        contact: ContactId,
        update: impl FnOnce(Access) -> Option<Access>,
    ) -> Option<Access> {
        let mut users = self.users.lock().unwrap();
        let access = users.get_mut(&contact)?;
        *access = update(*access)?;
        Some(*access)
    }

    fn notebook<T>(&self, contact: ContactId, f: impl FnOnce(&mut Notebook) -> T) -> T {
        f(self.notebooks.lock().unwrap().entry(contact).or_default())
    }

    fn set_beta(&self, enabled: bool) {
        self.beta.store(enabled, Ordering::Relaxed);
    }
}

struct Note {
    name: String,
    text: String,
}

impl Note {
    fn contains(&self, query: &str) -> bool {
        let query = query.to_lowercase();
        self.name.to_lowercase().contains(&query) || self.text.to_lowercase().contains(&query)
    }
}

#[derive(Default)]
struct Notebook(Vec<Note>);

impl Notebook {
    /// Formats matching notes as a list with tappable `/read_<number>` commands.
    fn list(&self, filter: impl Fn(&Note) -> bool) -> String {
        let lines: Vec<_> = (1..)
            .zip(&self.0)
            .filter(|(_, note)| filter(note))
            .map(|(number, note)| format!("{number}. {}  /read_{number}", note.name))
            .collect();

        lines.join("\n")
    }

    /// Returns the previous note with the same name.
    fn insert(&mut self, note: Note) -> Option<Note> {
        match self.0.iter_mut().find(|n| n.name == note.name) {
            Some(existing) => Some(std::mem::replace(existing, note)),
            None => {
                self.0.push(note);
                None
            }
        }
    }

    fn get(&self, number: NoteNumber) -> Option<&Note> {
        self.0.get(number.index())
    }

    fn remove(&mut self, number: NoteNumber) -> Option<Note> {
        (number.index() < self.0.len()).then(|| self.0.remove(number.index()))
    }

    /// Moves the note to the top. Returns `false` if there is no such note.
    fn pin(&mut self, number: NoteNumber) -> bool {
        match self.0.get_mut(..=number.index()) {
            Some(notes) => {
                notes.rotate_right(1);
                true
            }
            None => false,
        }
    }

    fn clear(&mut self) {
        self.0.clear();
    }
}
