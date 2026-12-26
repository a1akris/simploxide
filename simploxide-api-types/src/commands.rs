use {crate::utils::CommandSyntax, crate::*};

use std::fmt::Write;
/// ### Address commands
///
/// Bots can use these commands to automatically check and create address when initialized
///
/// ----
///
/// Create bot address.
///
/// *Network usage*: interactive.
///
/// *Syntax:*
///
/// ```
/// /_address <userId>[ pq_ratchet=on|off]
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiCreateMyAddress {
    pub user_id: i64,
    pub pq_ratchet: Option<bool>,
}

impl ApiCreateMyAddress {
    /// Creates a command with all `Option` parameters set to `None` and all `bool` parameters set to false
    pub fn new(user_id: i64) -> Self {
        Self {
            user_id,
            pq_ratchet: None,
        }
    }
}

impl CommandSyntax for ApiCreateMyAddress {
    const COMMAND_BUF_SIZE: usize = 64;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_address ");
        write!(buf, "{}", self.user_id).unwrap();
        if let Some(pq_ratchet) = &self.pq_ratchet {
            buf.push(' ');
            buf.push_str("pq_ratchet=");
            if *pq_ratchet {
                buf.push_str("on");
            } else {
                buf.push_str("off");
            }
        }
    }
}

/// ### Address commands
///
/// Bots can use these commands to automatically check and create address when initialized
///
/// ----
///
/// Delete bot address.
///
/// *Network usage*: background.
///
/// *Syntax:*
///
/// ```
/// /_delete_address <userId>
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiDeleteMyAddress {
    pub user_id: i64,
}

impl CommandSyntax for ApiDeleteMyAddress {
    const COMMAND_BUF_SIZE: usize = 64;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_delete_address ");
        write!(buf, "{}", self.user_id).unwrap();
    }
}

/// ### Address commands
///
/// Bots can use these commands to automatically check and create address when initialized
///
/// ----
///
/// Get bot address and settings.
///
/// *Network usage*: no.
///
/// *Syntax:*
///
/// ```
/// /_show_address <userId>
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiShowMyAddress {
    pub user_id: i64,
}

impl CommandSyntax for ApiShowMyAddress {
    const COMMAND_BUF_SIZE: usize = 64;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_show_address ");
        write!(buf, "{}", self.user_id).unwrap();
    }
}

/// ### Address commands
///
/// Bots can use these commands to automatically check and create address when initialized
///
/// ----
///
/// Add address to bot profile.
///
/// *Network usage*: interactive.
///
/// *Syntax:*
///
/// ```
/// /_profile_address <userId> on|off
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiSetProfileAddress {
    pub user_id: i64,
    pub enable: bool,
}

impl ApiSetProfileAddress {
    /// Creates a command with all `Option` parameters set to `None` and all `bool` parameters set to false
    pub fn new(user_id: i64) -> Self {
        Self {
            user_id,
            enable: false,
        }
    }
}

impl CommandSyntax for ApiSetProfileAddress {
    const COMMAND_BUF_SIZE: usize = 64;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_profile_address ");
        write!(buf, "{}", self.user_id).unwrap();
        buf.push(' ');
        if self.enable {
            buf.push_str("on");
        } else {
            buf.push_str("off");
        }
    }
}

/// ### Address commands
///
/// Bots can use these commands to automatically check and create address when initialized
///
/// ----
///
/// Set or remove SimpleX name of bot address. The name must be registered with the address short link.
///
/// *Network usage*: interactive.
///
/// *Syntax:*
///
/// ```
/// /_set domain <userId>[ <simplexDomain>]
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiSetUserDomain {
    pub user_id: i64,
    pub simplex_domain: Option<String>,
}

impl ApiSetUserDomain {
    /// Creates a command with all `Option` parameters set to `None` and all `bool` parameters set to false
    pub fn new(user_id: i64) -> Self {
        Self {
            user_id,
            simplex_domain: None,
        }
    }
}

impl CommandSyntax for ApiSetUserDomain {
    const COMMAND_BUF_SIZE: usize = 64;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_set ");
        buf.push_str("domain ");
        write!(buf, "{}", self.user_id).unwrap();
        if let Some(simplex_domain) = &self.simplex_domain {
            buf.push(' ');
            write!(buf, "{}", simplex_domain).unwrap();
        }
    }
}

/// ### Address commands
///
/// Bots can use these commands to automatically check and create address when initialized
///
/// ----
///
/// Set bot address settings.
///
/// *Network usage*: interactive.
///
/// *Syntax:*
///
/// ```
/// /_address_settings <userId>[ pq_ratchet=on|off] <json(settings)>
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiSetAddressSettings {
    pub user_id: i64,
    pub pq_ratchet: Option<bool>,
    pub settings: AddressSettings,
}

impl ApiSetAddressSettings {
    /// Creates a command with all `Option` parameters set to `None` and all `bool` parameters set to false
    pub fn new(user_id: i64, settings: AddressSettings) -> Self {
        Self {
            user_id,
            pq_ratchet: None,
            settings,
        }
    }
}

impl CommandSyntax for ApiSetAddressSettings {
    const COMMAND_BUF_SIZE: usize = 1024;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_address_settings ");
        write!(buf, "{}", self.user_id).unwrap();
        if let Some(pq_ratchet) = &self.pq_ratchet {
            buf.push(' ');
            buf.push_str("pq_ratchet=");
            if *pq_ratchet {
                buf.push_str("on");
            } else {
                buf.push_str("off");
            }
        }
        buf.push(' ');
        // SAFETY: serde_json guarantees to produce valid UTF-8 sequences
        unsafe {
            serde_json::to_writer(buf.as_mut_vec(), &self.settings).unwrap();
        }
    }
}

/// ### Message commands
///
/// Commands to send, update, delete, moderate messages and set message reactions
///
/// ----
///
/// Send messages.
///
/// *Network usage*: background.
///
/// *Syntax:*
///
/// ```
/// /_send <str(sendRef)>[ live=on][ ttl=<ttl>][ sign=on] json <json(composedMessages)>
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiSendMessages {
    pub send_ref: ChatRef,
    pub live_message: bool,
    pub ttl: Option<i32>,
    pub sign_messages: bool,
    pub composed_messages: Vec<ComposedMessage>,
}

impl ApiSendMessages {
    /// Creates a command with all `Option` parameters set to `None` and all `bool` parameters set to false
    pub fn new(send_ref: ChatRef, composed_messages: Vec<ComposedMessage>) -> Self {
        Self {
            send_ref,
            live_message: false,
            ttl: None,
            sign_messages: false,
            composed_messages,
        }
    }
}

impl CommandSyntax for ApiSendMessages {
    const COMMAND_BUF_SIZE: usize = 1024;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_send ");
        self.send_ref.append_command_syntax(buf);
        if self.live_message {
            buf.push(' ');
            buf.push_str("live=");
            buf.push_str("on");
        }
        if let Some(ttl) = &self.ttl {
            buf.push(' ');
            buf.push_str("ttl=");
            write!(buf, "{}", ttl).unwrap();
        }
        if self.sign_messages {
            buf.push(' ');
            buf.push_str("sign=");
            buf.push_str("on");
        }
        buf.push(' ');
        buf.push_str("json ");
        // SAFETY: serde_json guarantees to produce valid UTF-8 sequences
        unsafe {
            serde_json::to_writer(buf.as_mut_vec(), &self.composed_messages).unwrap();
        }
    }
}

/// ### Message commands
///
/// Commands to send, update, delete, moderate messages and set message reactions
///
/// ----
///
/// Update message.
///
/// *Network usage*: background.
///
/// *Syntax:*
///
/// ```
/// /_update item <str(chatRef)> <chatItemId>[ live=on] json <json(updatedMessage)>
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiUpdateChatItem {
    pub chat_ref: ChatRef,
    pub chat_item_id: i64,
    pub live_message: bool,
    pub updated_message: UpdatedMessage,
}

impl ApiUpdateChatItem {
    /// Creates a command with all `Option` parameters set to `None` and all `bool` parameters set to false
    pub fn new(chat_ref: ChatRef, chat_item_id: i64, updated_message: UpdatedMessage) -> Self {
        Self {
            chat_ref,
            chat_item_id,
            live_message: false,
            updated_message,
        }
    }
}

impl CommandSyntax for ApiUpdateChatItem {
    const COMMAND_BUF_SIZE: usize = 1024;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_update ");
        buf.push_str("item ");
        self.chat_ref.append_command_syntax(buf);
        buf.push(' ');
        write!(buf, "{}", self.chat_item_id).unwrap();
        if self.live_message {
            buf.push(' ');
            buf.push_str("live=");
            buf.push_str("on");
        }
        buf.push(' ');
        buf.push_str("json ");
        // SAFETY: serde_json guarantees to produce valid UTF-8 sequences
        unsafe {
            serde_json::to_writer(buf.as_mut_vec(), &self.updated_message).unwrap();
        }
    }
}

/// ### Message commands
///
/// Commands to send, update, delete, moderate messages and set message reactions
///
/// ----
///
/// Delete message.
///
/// *Network usage*: background.
///
/// *Syntax:*
///
/// ```
/// /_delete item <str(chatRef)> <chatItemIds[0]>[,<chatItemIds[1]>...] broadcast|internal|internalMark|history
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiDeleteChatItem {
    pub chat_ref: ChatRef,
    pub chat_item_ids: Vec<i64>,
    pub delete_mode: CIDeleteMode,
}

impl CommandSyntax for ApiDeleteChatItem {
    const COMMAND_BUF_SIZE: usize = 256;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_delete ");
        buf.push_str("item ");
        self.chat_ref.append_command_syntax(buf);
        buf.push(' ');
        let mut iter = self.chat_item_ids.iter();
        if let Some(el) = iter.next() {
            write!(buf, "{el}").unwrap();
        }
        for el in iter {
            buf.push(',');
            write!(buf, "{el}").unwrap();
        }
        buf.push(' ');
        match self.delete_mode {
            CIDeleteMode::Broadcast => {
                buf.push_str("broadcast");
            }
            CIDeleteMode::Internal => {
                buf.push_str("internal");
            }
            CIDeleteMode::InternalMark => {
                buf.push_str("internalMark");
            }
            CIDeleteMode::History => {
                buf.push_str("history");
            }
        }
    }
}

/// ### Message commands
///
/// Commands to send, update, delete, moderate messages and set message reactions
///
/// ----
///
/// Moderate message. Requires Moderator role (and higher than message author's).
///
/// *Network usage*: background.
///
/// *Syntax:*
///
/// ```
/// /_delete member item #<groupId> <chatItemIds[0]>[,<chatItemIds[1]>...]
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiDeleteMemberChatItem {
    pub group_id: i64,
    pub chat_item_ids: Vec<i64>,
}

impl CommandSyntax for ApiDeleteMemberChatItem {
    const COMMAND_BUF_SIZE: usize = 256;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_delete ");
        buf.push_str("member ");
        buf.push_str("item ");
        buf.push('#');
        write!(buf, "{}", self.group_id).unwrap();
        buf.push(' ');
        let mut iter = self.chat_item_ids.iter();
        if let Some(el) = iter.next() {
            write!(buf, "{el}").unwrap();
        }
        for el in iter {
            buf.push(',');
            write!(buf, "{el}").unwrap();
        }
    }
}

/// ### Message commands
///
/// Commands to send, update, delete, moderate messages and set message reactions
///
/// ----
///
/// Add/remove message reaction.
///
/// *Network usage*: background.
///
/// *Syntax:*
///
/// ```
/// /_reaction <str(chatRef)> <chatItemId> on|off <json(reaction)>
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiChatItemReaction {
    pub chat_ref: ChatRef,
    pub chat_item_id: i64,
    pub add: bool,
    pub reaction: MsgReaction,
}

impl ApiChatItemReaction {
    /// Creates a command with all `Option` parameters set to `None` and all `bool` parameters set to false
    pub fn new(chat_ref: ChatRef, chat_item_id: i64, reaction: MsgReaction) -> Self {
        Self {
            chat_ref,
            chat_item_id,
            add: false,
            reaction,
        }
    }
}

impl CommandSyntax for ApiChatItemReaction {
    const COMMAND_BUF_SIZE: usize = 1024;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_reaction ");
        self.chat_ref.append_command_syntax(buf);
        buf.push(' ');
        write!(buf, "{}", self.chat_item_id).unwrap();
        buf.push(' ');
        if self.add {
            buf.push_str("on");
        } else {
            buf.push_str("off");
        }
        buf.push(' ');
        // SAFETY: serde_json guarantees to produce valid UTF-8 sequences
        unsafe {
            serde_json::to_writer(buf.as_mut_vec(), &self.reaction).unwrap();
        }
    }
}

/// ### Message commands
///
/// Commands to send, update, delete, moderate messages and set message reactions
///
/// ----
///
/// Share user address card
///
/// *Network usage*: no.
///
/// *Syntax:*
///
/// ```
/// /_share address <str(toSendRef)>
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiShareMyAddress {
    pub to_send_ref: ChatRef,
}

impl CommandSyntax for ApiShareMyAddress {
    const COMMAND_BUF_SIZE: usize = 64;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_share ");
        buf.push_str("address ");
        self.to_send_ref.append_command_syntax(buf);
    }
}

/// ### Message commands
///
/// Commands to send, update, delete, moderate messages and set message reactions
///
/// ----
///
/// Share channel address
///
/// *Network usage*: no.
///
/// *Syntax:*
///
/// ```
/// /_share chat content <str(shareChatRef)> <str(toSendRef)>
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiShareChatMsgContent {
    pub share_chat_ref: ChatRef,
    pub to_send_ref: ChatRef,
}

impl CommandSyntax for ApiShareChatMsgContent {
    const COMMAND_BUF_SIZE: usize = 64;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_share ");
        buf.push_str("chat ");
        buf.push_str("content ");
        self.share_chat_ref.append_command_syntax(buf);
        buf.push(' ');
        self.to_send_ref.append_command_syntax(buf);
    }
}

/// ### File commands
///
/// Commands to receive and to cancel files. Files are sent as part of the message, there are no separate commands to send files.
///
/// ----
///
/// Receive file.
///
/// *Network usage*: no.
///
/// *Syntax:*
///
/// ```
/// /freceive <fileId>[ approved_relays=on][ encrypt=on|off][ inline=on|off][ <filePath>]
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ReceiveFile {
    pub file_id: i64,
    pub user_approved_relays: bool,
    pub store_encrypted: Option<bool>,
    pub file_inline: Option<bool>,
    pub file_path: Option<String>,
}

impl ReceiveFile {
    /// Creates a command with all `Option` parameters set to `None` and all `bool` parameters set to false
    pub fn new(file_id: i64) -> Self {
        Self {
            file_id,
            user_approved_relays: false,
            store_encrypted: None,
            file_inline: None,
            file_path: None,
        }
    }
}

impl CommandSyntax for ReceiveFile {
    const COMMAND_BUF_SIZE: usize = 256;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/freceive ");
        write!(buf, "{}", self.file_id).unwrap();
        if self.user_approved_relays {
            buf.push(' ');
            buf.push_str("approved_relays=");
            buf.push_str("on");
        }
        if let Some(store_encrypted) = &self.store_encrypted {
            buf.push(' ');
            buf.push_str("encrypt=");
            if *store_encrypted {
                buf.push_str("on");
            } else {
                buf.push_str("off");
            }
        }
        if let Some(file_inline) = &self.file_inline {
            buf.push(' ');
            buf.push_str("inline=");
            if *file_inline {
                buf.push_str("on");
            } else {
                buf.push_str("off");
            }
        }
        if let Some(file_path) = &self.file_path {
            buf.push(' ');
            write!(buf, "{}", file_path).unwrap();
        }
    }
}

/// ### File commands
///
/// Commands to receive and to cancel files. Files are sent as part of the message, there are no separate commands to send files.
///
/// ----
///
/// Cancel file.
///
/// *Network usage*: background.
///
/// *Syntax:*
///
/// ```
/// /fcancel <fileId>
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct CancelFile {
    pub file_id: i64,
}

impl CommandSyntax for CancelFile {
    const COMMAND_BUF_SIZE: usize = 64;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/fcancel ");
        write!(buf, "{}", self.file_id).unwrap();
    }
}

/// ### Group commands
///
/// Commands to manage and moderate groups. These commands can be used with business chats as well - they are groups. E.g., a common scenario would be to add human agents to business chat with the customer who connected via business address.
///
/// ----
///
/// Add contact to group. Requires bot to have Admin role.
///
/// *Network usage*: interactive.
///
/// *Syntax:*
///
/// ```
/// /_add #<groupId> <contactId> relay|observer|author|member|moderator|admin|owner
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiAddMember {
    pub group_id: i64,
    pub contact_id: i64,
    pub member_role: GroupMemberRole,
}

impl CommandSyntax for ApiAddMember {
    const COMMAND_BUF_SIZE: usize = 256;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_add ");
        buf.push('#');
        write!(buf, "{}", self.group_id).unwrap();
        buf.push(' ');
        write!(buf, "{}", self.contact_id).unwrap();
        buf.push(' ');
        match self.member_role {
            GroupMemberRole::Relay => {
                buf.push_str("relay");
            }
            GroupMemberRole::Observer => {
                buf.push_str("observer");
            }
            GroupMemberRole::Author => {
                buf.push_str("author");
            }
            GroupMemberRole::Member => {
                buf.push_str("member");
            }
            GroupMemberRole::Moderator => {
                buf.push_str("moderator");
            }
            GroupMemberRole::Admin => {
                buf.push_str("admin");
            }
            GroupMemberRole::Owner => {
                buf.push_str("owner");
            }
        }
    }
}

/// ### Group commands
///
/// Commands to manage and moderate groups. These commands can be used with business chats as well - they are groups. E.g., a common scenario would be to add human agents to business chat with the customer who connected via business address.
///
/// ----
///
/// Add member of another group to group. Requires bot to have Admin role in the group, and direct messages allowed for its role in another group.
///
/// *Network usage*: interactive.
///
/// *Syntax:*
///
/// ```
/// /_add #<groupId> #<viaGroupId> <groupMemberId> relay|observer|author|member|moderator|admin|owner
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiAddMemberViaGroup {
    pub group_id: i64,
    pub via_group_id: i64,
    pub group_member_id: i64,
    pub member_role: GroupMemberRole,
}

impl CommandSyntax for ApiAddMemberViaGroup {
    const COMMAND_BUF_SIZE: usize = 256;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_add ");
        buf.push('#');
        write!(buf, "{}", self.group_id).unwrap();
        buf.push(' ');
        buf.push('#');
        write!(buf, "{}", self.via_group_id).unwrap();
        buf.push(' ');
        write!(buf, "{}", self.group_member_id).unwrap();
        buf.push(' ');
        match self.member_role {
            GroupMemberRole::Relay => {
                buf.push_str("relay");
            }
            GroupMemberRole::Observer => {
                buf.push_str("observer");
            }
            GroupMemberRole::Author => {
                buf.push_str("author");
            }
            GroupMemberRole::Member => {
                buf.push_str("member");
            }
            GroupMemberRole::Moderator => {
                buf.push_str("moderator");
            }
            GroupMemberRole::Admin => {
                buf.push_str("admin");
            }
            GroupMemberRole::Owner => {
                buf.push_str("owner");
            }
        }
    }
}

/// ### Group commands
///
/// Commands to manage and moderate groups. These commands can be used with business chats as well - they are groups. E.g., a common scenario would be to add human agents to business chat with the customer who connected via business address.
///
/// ----
///
/// Join group.
///
/// *Network usage*: interactive.
///
/// *Syntax:*
///
/// ```
/// /_join #<groupId>
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiJoinGroup {
    pub group_id: i64,
}

impl CommandSyntax for ApiJoinGroup {
    const COMMAND_BUF_SIZE: usize = 64;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_join ");
        buf.push('#');
        write!(buf, "{}", self.group_id).unwrap();
    }
}

/// ### Group commands
///
/// Commands to manage and moderate groups. These commands can be used with business chats as well - they are groups. E.g., a common scenario would be to add human agents to business chat with the customer who connected via business address.
///
/// ----
///
/// Accept group member. Requires Admin role.
///
/// *Network usage*: background.
///
/// *Syntax:*
///
/// ```
/// /_accept member #<groupId> <groupMemberId> relay|observer|author|member|moderator|admin|owner
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiAcceptMember {
    pub group_id: i64,
    pub group_member_id: i64,
    pub member_role: GroupMemberRole,
}

impl CommandSyntax for ApiAcceptMember {
    const COMMAND_BUF_SIZE: usize = 256;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_accept ");
        buf.push_str("member ");
        buf.push('#');
        write!(buf, "{}", self.group_id).unwrap();
        buf.push(' ');
        write!(buf, "{}", self.group_member_id).unwrap();
        buf.push(' ');
        match self.member_role {
            GroupMemberRole::Relay => {
                buf.push_str("relay");
            }
            GroupMemberRole::Observer => {
                buf.push_str("observer");
            }
            GroupMemberRole::Author => {
                buf.push_str("author");
            }
            GroupMemberRole::Member => {
                buf.push_str("member");
            }
            GroupMemberRole::Moderator => {
                buf.push_str("moderator");
            }
            GroupMemberRole::Admin => {
                buf.push_str("admin");
            }
            GroupMemberRole::Owner => {
                buf.push_str("owner");
            }
        }
    }
}

/// ### Group commands
///
/// Commands to manage and moderate groups. These commands can be used with business chats as well - they are groups. E.g., a common scenario would be to add human agents to business chat with the customer who connected via business address.
///
/// ----
///
/// Set members role. Requires Admin role.
///
/// *Network usage*: background.
///
/// *Syntax:*
///
/// ```
/// /_member role #<groupId> <groupMemberIds[0]>[,<groupMemberIds[1]>...] relay|observer|author|member|moderator|admin|owner
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiMembersRole {
    pub group_id: i64,
    pub group_member_ids: Vec<i64>,
    pub member_role: GroupMemberRole,
}

impl CommandSyntax for ApiMembersRole {
    const COMMAND_BUF_SIZE: usize = 256;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_member ");
        buf.push_str("role ");
        buf.push('#');
        write!(buf, "{}", self.group_id).unwrap();
        buf.push(' ');
        let mut iter = self.group_member_ids.iter();
        if let Some(el) = iter.next() {
            write!(buf, "{el}").unwrap();
        }
        for el in iter {
            buf.push(',');
            write!(buf, "{el}").unwrap();
        }
        buf.push(' ');
        match self.member_role {
            GroupMemberRole::Relay => {
                buf.push_str("relay");
            }
            GroupMemberRole::Observer => {
                buf.push_str("observer");
            }
            GroupMemberRole::Author => {
                buf.push_str("author");
            }
            GroupMemberRole::Member => {
                buf.push_str("member");
            }
            GroupMemberRole::Moderator => {
                buf.push_str("moderator");
            }
            GroupMemberRole::Admin => {
                buf.push_str("admin");
            }
            GroupMemberRole::Owner => {
                buf.push_str("owner");
            }
        }
    }
}

/// ### Group commands
///
/// Commands to manage and moderate groups. These commands can be used with business chats as well - they are groups. E.g., a common scenario would be to add human agents to business chat with the customer who connected via business address.
///
/// ----
///
/// Block members. Requires Moderator role.
///
/// *Network usage*: background.
///
/// *Syntax:*
///
/// ```
/// /_block #<groupId> <groupMemberIds[0]>[,<groupMemberIds[1]>...] blocked=on|off
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiBlockMembersForAll {
    pub group_id: i64,
    pub group_member_ids: Vec<i64>,
    pub blocked: bool,
}

impl ApiBlockMembersForAll {
    /// Creates a command with all `Option` parameters set to `None` and all `bool` parameters set to false
    pub fn new(group_id: i64, group_member_ids: Vec<i64>) -> Self {
        Self {
            group_id,
            group_member_ids,
            blocked: false,
        }
    }
}

impl CommandSyntax for ApiBlockMembersForAll {
    const COMMAND_BUF_SIZE: usize = 256;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_block ");
        buf.push('#');
        write!(buf, "{}", self.group_id).unwrap();
        buf.push(' ');
        let mut iter = self.group_member_ids.iter();
        if let Some(el) = iter.next() {
            write!(buf, "{el}").unwrap();
        }
        for el in iter {
            buf.push(',');
            write!(buf, "{el}").unwrap();
        }
        buf.push(' ');
        buf.push_str("blocked=");
        if self.blocked {
            buf.push_str("on");
        } else {
            buf.push_str("off");
        }
    }
}

/// ### Group commands
///
/// Commands to manage and moderate groups. These commands can be used with business chats as well - they are groups. E.g., a common scenario would be to add human agents to business chat with the customer who connected via business address.
///
/// ----
///
/// Remove members. Requires Admin role.
///
/// *Network usage*: background.
///
/// *Syntax:*
///
/// ```
/// /_remove #<groupId> <groupMemberIds[0]>[,<groupMemberIds[1]>...][ messages=on]
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiRemoveMembers {
    pub group_id: i64,
    pub group_member_ids: Vec<i64>,
    pub with_messages: bool,
}

impl ApiRemoveMembers {
    /// Creates a command with all `Option` parameters set to `None` and all `bool` parameters set to false
    pub fn new(group_id: i64, group_member_ids: Vec<i64>) -> Self {
        Self {
            group_id,
            group_member_ids,
            with_messages: false,
        }
    }
}

impl CommandSyntax for ApiRemoveMembers {
    const COMMAND_BUF_SIZE: usize = 256;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_remove ");
        buf.push('#');
        write!(buf, "{}", self.group_id).unwrap();
        buf.push(' ');
        let mut iter = self.group_member_ids.iter();
        if let Some(el) = iter.next() {
            write!(buf, "{el}").unwrap();
        }
        for el in iter {
            buf.push(',');
            write!(buf, "{el}").unwrap();
        }
        if self.with_messages {
            buf.push(' ');
            buf.push_str("messages=");
            buf.push_str("on");
        }
    }
}

/// ### Group commands
///
/// Commands to manage and moderate groups. These commands can be used with business chats as well - they are groups. E.g., a common scenario would be to add human agents to business chat with the customer who connected via business address.
///
/// ----
///
/// Leave group.
///
/// *Network usage*: background.
///
/// *Syntax:*
///
/// ```
/// /_leave #<groupId>
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiLeaveGroup {
    pub group_id: i64,
}

impl CommandSyntax for ApiLeaveGroup {
    const COMMAND_BUF_SIZE: usize = 64;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_leave ");
        buf.push('#');
        write!(buf, "{}", self.group_id).unwrap();
    }
}

/// ### Group commands
///
/// Commands to manage and moderate groups. These commands can be used with business chats as well - they are groups. E.g., a common scenario would be to add human agents to business chat with the customer who connected via business address.
///
/// ----
///
/// Get group members.
///
/// *Network usage*: no.
///
/// *Syntax:*
///
/// ```
/// /_members #<groupId>
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiListMembers {
    pub group_id: i64,
}

impl CommandSyntax for ApiListMembers {
    const COMMAND_BUF_SIZE: usize = 64;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_members ");
        buf.push('#');
        write!(buf, "{}", self.group_id).unwrap();
    }
}

/// ### Group commands
///
/// Commands to manage and moderate groups. These commands can be used with business chats as well - they are groups. E.g., a common scenario would be to add human agents to business chat with the customer who connected via business address.
///
/// ----
///
/// Create a direct message contact with a group member.
///
/// *Network usage*: interactive.
///
/// *Syntax:*
///
/// ```
/// /_create member contact #<groupId> <groupMemberId>
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiCreateMemberContact {
    pub group_id: i64,
    pub group_member_id: i64,
}

impl CommandSyntax for ApiCreateMemberContact {
    const COMMAND_BUF_SIZE: usize = 64;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_create ");
        buf.push_str("member ");
        buf.push_str("contact ");
        buf.push('#');
        write!(buf, "{}", self.group_id).unwrap();
        buf.push(' ');
        write!(buf, "{}", self.group_member_id).unwrap();
    }
}

/// ### Group commands
///
/// Commands to manage and moderate groups. These commands can be used with business chats as well - they are groups. E.g., a common scenario would be to add human agents to business chat with the customer who connected via business address.
///
/// ----
///
/// Send a direct message invitation to a group member contact.
///
/// *Network usage*: background.
///
/// *Syntax:*
///
/// ```
/// /_invite member contact @<contactId>[ json <json(msgContent_)>]
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiSendMemberContactInvitation {
    pub contact_id: i64,
    pub msg_content: Option<MsgContent>,
}

impl ApiSendMemberContactInvitation {
    /// Creates a command with all `Option` parameters set to `None` and all `bool` parameters set to false
    pub fn new(contact_id: i64) -> Self {
        Self {
            contact_id,
            msg_content: None,
        }
    }
}

impl CommandSyntax for ApiSendMemberContactInvitation {
    const COMMAND_BUF_SIZE: usize = 1024;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_invite ");
        buf.push_str("member ");
        buf.push_str("contact ");
        buf.push('@');
        write!(buf, "{}", self.contact_id).unwrap();
        if let Some(msg_content) = &self.msg_content {
            buf.push(' ');
            buf.push_str("json ");
            // SAFETY: serde_json guarantees to produce valid UTF-8 sequences
            unsafe {
                serde_json::to_writer(buf.as_mut_vec(), &msg_content).unwrap();
            }
        }
    }
}

/// ### Group commands
///
/// Commands to manage and moderate groups. These commands can be used with business chats as well - they are groups. E.g., a common scenario would be to add human agents to business chat with the customer who connected via business address.
///
/// ----
///
/// Create group.
///
/// *Network usage*: no.
///
/// *Syntax:*
///
/// ```
/// /_group <userId>[ incognito=on] <json(groupProfile)>
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiNewGroup {
    pub user_id: i64,
    pub incognito: bool,
    pub group_profile: GroupProfile,
}

impl ApiNewGroup {
    /// Creates a command with all `Option` parameters set to `None` and all `bool` parameters set to false
    pub fn new(user_id: i64, group_profile: GroupProfile) -> Self {
        Self {
            user_id,
            incognito: false,
            group_profile,
        }
    }
}

impl CommandSyntax for ApiNewGroup {
    const COMMAND_BUF_SIZE: usize = 1024;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_group ");
        write!(buf, "{}", self.user_id).unwrap();
        if self.incognito {
            buf.push(' ');
            buf.push_str("incognito=");
            buf.push_str("on");
        }
        buf.push(' ');
        // SAFETY: serde_json guarantees to produce valid UTF-8 sequences
        unsafe {
            serde_json::to_writer(buf.as_mut_vec(), &self.group_profile).unwrap();
        }
    }
}

/// ### Group commands
///
/// Commands to manage and moderate groups. These commands can be used with business chats as well - they are groups. E.g., a common scenario would be to add human agents to business chat with the customer who connected via business address.
///
/// ----
///
/// Create public group.
///
/// *Network usage*: interactive.
///
/// *Syntax:*
///
/// ```
/// /_public group <userId>[ incognito=on] <relayIds[0]>[,<relayIds[1]>...] <json(groupProfile)>
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiNewPublicGroup {
    pub user_id: i64,
    pub incognito: bool,
    pub relay_ids: Vec<i64>,
    pub group_profile: GroupProfile,
}

impl ApiNewPublicGroup {
    /// Creates a command with all `Option` parameters set to `None` and all `bool` parameters set to false
    pub fn new(user_id: i64, relay_ids: Vec<i64>, group_profile: GroupProfile) -> Self {
        Self {
            user_id,
            incognito: false,
            relay_ids,
            group_profile,
        }
    }
}

impl CommandSyntax for ApiNewPublicGroup {
    const COMMAND_BUF_SIZE: usize = 1024;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_public ");
        buf.push_str("group ");
        write!(buf, "{}", self.user_id).unwrap();
        if self.incognito {
            buf.push(' ');
            buf.push_str("incognito=");
            buf.push_str("on");
        }
        buf.push(' ');
        let mut iter = self.relay_ids.iter();
        if let Some(el) = iter.next() {
            write!(buf, "{el}").unwrap();
        }
        for el in iter {
            buf.push(',');
            write!(buf, "{el}").unwrap();
        }
        buf.push(' ');
        // SAFETY: serde_json guarantees to produce valid UTF-8 sequences
        unsafe {
            serde_json::to_writer(buf.as_mut_vec(), &self.group_profile).unwrap();
        }
    }
}

/// ### Group commands
///
/// Commands to manage and moderate groups. These commands can be used with business chats as well - they are groups. E.g., a common scenario would be to add human agents to business chat with the customer who connected via business address.
///
/// ----
///
/// Get group relays.
///
/// *Network usage*: no.
///
/// *Syntax:*
///
/// ```
/// /_get relays #<groupId>
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiGetGroupRelays {
    pub group_id: i64,
}

impl CommandSyntax for ApiGetGroupRelays {
    const COMMAND_BUF_SIZE: usize = 64;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_get ");
        buf.push_str("relays ");
        buf.push('#');
        write!(buf, "{}", self.group_id).unwrap();
    }
}

/// ### Group commands
///
/// Commands to manage and moderate groups. These commands can be used with business chats as well - they are groups. E.g., a common scenario would be to add human agents to business chat with the customer who connected via business address.
///
/// ----
///
/// Add relays to group.
///
/// *Network usage*: interactive.
///
/// *Syntax:*
///
/// ```
/// /_add relays #<groupId> <relayIds[0]>[,<relayIds[1]>...]
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiAddGroupRelays {
    pub group_id: i64,
    pub relay_ids: Vec<i64>,
}

impl CommandSyntax for ApiAddGroupRelays {
    const COMMAND_BUF_SIZE: usize = 256;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_add ");
        buf.push_str("relays ");
        buf.push('#');
        write!(buf, "{}", self.group_id).unwrap();
        buf.push(' ');
        let mut iter = self.relay_ids.iter();
        if let Some(el) = iter.next() {
            write!(buf, "{el}").unwrap();
        }
        for el in iter {
            buf.push(',');
            write!(buf, "{el}").unwrap();
        }
    }
}

/// ### Group commands
///
/// Commands to manage and moderate groups. These commands can be used with business chats as well - they are groups. E.g., a common scenario would be to add human agents to business chat with the customer who connected via business address.
///
/// ----
///
/// Clear relay rejection for a channel (relay operator).
///
/// *Network usage*: background.
///
/// *Syntax:*
///
/// ```
/// /_relay allow #<groupId>
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiAllowRelayGroup {
    pub group_id: i64,
}

impl CommandSyntax for ApiAllowRelayGroup {
    const COMMAND_BUF_SIZE: usize = 64;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_relay ");
        buf.push_str("allow ");
        buf.push('#');
        write!(buf, "{}", self.group_id).unwrap();
    }
}

/// ### Group commands
///
/// Commands to manage and moderate groups. These commands can be used with business chats as well - they are groups. E.g., a common scenario would be to add human agents to business chat with the customer who connected via business address.
///
/// ----
///
/// Update group profile.
///
/// *Network usage*: background.
///
/// *Syntax:*
///
/// ```
/// /_group_profile #<groupId> <json(groupProfile)>
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiUpdateGroupProfile {
    pub group_id: i64,
    pub group_profile: GroupProfile,
}

impl CommandSyntax for ApiUpdateGroupProfile {
    const COMMAND_BUF_SIZE: usize = 1024;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_group_profile ");
        buf.push('#');
        write!(buf, "{}", self.group_id).unwrap();
        buf.push(' ');
        // SAFETY: serde_json guarantees to produce valid UTF-8 sequences
        unsafe {
            serde_json::to_writer(buf.as_mut_vec(), &self.group_profile).unwrap();
        }
    }
}

/// ### Group commands
///
/// Commands to manage and moderate groups. These commands can be used with business chats as well - they are groups. E.g., a common scenario would be to add human agents to business chat with the customer who connected via business address.
///
/// ----
///
/// Verify group domain
///
/// *Network usage*: interactive.
///
/// *Syntax:*
///
/// ```
/// /_verify domain #<groupId>
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiVerifyGroupDomain {
    pub group_id: i64,
}

impl CommandSyntax for ApiVerifyGroupDomain {
    const COMMAND_BUF_SIZE: usize = 64;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_verify ");
        buf.push_str("domain ");
        buf.push('#');
        write!(buf, "{}", self.group_id).unwrap();
    }
}

/// ### Group link commands
///
/// These commands can be used by bots that manage multiple public groups
///
/// ----
///
/// Create group link.
///
/// *Network usage*: interactive.
///
/// *Syntax:*
///
/// ```
/// /_create link #<groupId> relay|observer|author|member|moderator|admin|owner
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiCreateGroupLink {
    pub group_id: i64,
    pub member_role: GroupMemberRole,
}

impl CommandSyntax for ApiCreateGroupLink {
    const COMMAND_BUF_SIZE: usize = 64;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_create ");
        buf.push_str("link ");
        buf.push('#');
        write!(buf, "{}", self.group_id).unwrap();
        buf.push(' ');
        match self.member_role {
            GroupMemberRole::Relay => {
                buf.push_str("relay");
            }
            GroupMemberRole::Observer => {
                buf.push_str("observer");
            }
            GroupMemberRole::Author => {
                buf.push_str("author");
            }
            GroupMemberRole::Member => {
                buf.push_str("member");
            }
            GroupMemberRole::Moderator => {
                buf.push_str("moderator");
            }
            GroupMemberRole::Admin => {
                buf.push_str("admin");
            }
            GroupMemberRole::Owner => {
                buf.push_str("owner");
            }
        }
    }
}

/// ### Group link commands
///
/// These commands can be used by bots that manage multiple public groups
///
/// ----
///
/// Set member role for group link.
///
/// *Network usage*: no.
///
/// *Syntax:*
///
/// ```
/// /_set link role #<groupId> relay|observer|author|member|moderator|admin|owner
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiGroupLinkMemberRole {
    pub group_id: i64,
    pub member_role: GroupMemberRole,
}

impl CommandSyntax for ApiGroupLinkMemberRole {
    const COMMAND_BUF_SIZE: usize = 64;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_set ");
        buf.push_str("link ");
        buf.push_str("role ");
        buf.push('#');
        write!(buf, "{}", self.group_id).unwrap();
        buf.push(' ');
        match self.member_role {
            GroupMemberRole::Relay => {
                buf.push_str("relay");
            }
            GroupMemberRole::Observer => {
                buf.push_str("observer");
            }
            GroupMemberRole::Author => {
                buf.push_str("author");
            }
            GroupMemberRole::Member => {
                buf.push_str("member");
            }
            GroupMemberRole::Moderator => {
                buf.push_str("moderator");
            }
            GroupMemberRole::Admin => {
                buf.push_str("admin");
            }
            GroupMemberRole::Owner => {
                buf.push_str("owner");
            }
        }
    }
}

/// ### Group link commands
///
/// These commands can be used by bots that manage multiple public groups
///
/// ----
///
/// Delete group link.
///
/// *Network usage*: background.
///
/// *Syntax:*
///
/// ```
/// /_delete link #<groupId>
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiDeleteGroupLink {
    pub group_id: i64,
}

impl CommandSyntax for ApiDeleteGroupLink {
    const COMMAND_BUF_SIZE: usize = 64;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_delete ");
        buf.push_str("link ");
        buf.push('#');
        write!(buf, "{}", self.group_id).unwrap();
    }
}

/// ### Group link commands
///
/// These commands can be used by bots that manage multiple public groups
///
/// ----
///
/// Get group link.
///
/// *Network usage*: no.
///
/// *Syntax:*
///
/// ```
/// /_get link #<groupId>
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiGetGroupLink {
    pub group_id: i64,
}

impl CommandSyntax for ApiGetGroupLink {
    const COMMAND_BUF_SIZE: usize = 64;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_get ");
        buf.push_str("link ");
        buf.push('#');
        write!(buf, "{}", self.group_id).unwrap();
    }
}

/// ### Connection commands
///
/// These commands may be used to create connections. Most bots do not need to use them - bot users will connect via bot address with auto-accept enabled.
///
/// ----
///
/// Create 1-time invitation link.
///
/// *Network usage*: interactive.
///
/// *Syntax:*
///
/// ```
/// /_connect <userId>[ incognito=on]
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiAddContact {
    pub user_id: i64,
    pub incognito: bool,
}

impl ApiAddContact {
    /// Creates a command with all `Option` parameters set to `None` and all `bool` parameters set to false
    pub fn new(user_id: i64) -> Self {
        Self {
            user_id,
            incognito: false,
        }
    }
}

impl CommandSyntax for ApiAddContact {
    const COMMAND_BUF_SIZE: usize = 64;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_connect ");
        write!(buf, "{}", self.user_id).unwrap();
        if self.incognito {
            buf.push(' ');
            buf.push_str("incognito=");
            buf.push_str("on");
        }
    }
}

/// ### Connection commands
///
/// These commands may be used to create connections. Most bots do not need to use them - bot users will connect via bot address with auto-accept enabled.
///
/// ----
///
/// Determine SimpleX link type and if the bot is already connected via this link or name.
///
/// *Network usage*: interactive.
///
/// *Syntax:*
///
/// ```
/// /_connect plan <userId> <connectTarget><str(resolveMode)>[ sig=<json(linkOwnerSig)>]
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiConnectPlan {
    pub user_id: i64,
    pub connect_target: Option<String>,
    pub resolve_mode: PlanResolveMode,
    pub link_owner_sig: Option<LinkOwnerSig>,
}

impl ApiConnectPlan {
    /// Creates a command with all `Option` parameters set to `None` and all `bool` parameters set to false
    pub fn new(user_id: i64, resolve_mode: PlanResolveMode) -> Self {
        Self {
            user_id,
            connect_target: None,
            resolve_mode,
            link_owner_sig: None,
        }
    }
}

impl CommandSyntax for ApiConnectPlan {
    const COMMAND_BUF_SIZE: usize = 1024;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_connect ");
        buf.push_str("plan ");
        write!(buf, "{}", self.user_id).unwrap();
        buf.push(' ');
        write!(
            buf,
            "{}",
            self.connect_target.as_deref().unwrap_or_default()
        )
        .unwrap();
        self.resolve_mode.append_command_syntax(buf);
        if let Some(link_owner_sig) = &self.link_owner_sig {
            buf.push(' ');
            buf.push_str("sig=");
            // SAFETY: serde_json guarantees to produce valid UTF-8 sequences
            unsafe {
                serde_json::to_writer(buf.as_mut_vec(), &link_owner_sig).unwrap();
            }
        }
    }
}

/// ### Connection commands
///
/// These commands may be used to create connections. Most bots do not need to use them - bot users will connect via bot address with auto-accept enabled.
///
/// ----
///
/// Connect via prepared SimpleX link. The link can be 1-time invitation link, contact address or group link.
///
/// *Network usage*: interactive.
///
/// *Syntax:*
///
/// ```
/// /_connect <userId>[ incognito=on][ <str(preparedLink_)>]
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiConnect {
    pub user_id: i64,
    pub incognito: bool,
    pub prepared_link: Option<CreatedConnLink>,
}

impl ApiConnect {
    /// Creates a command with all `Option` parameters set to `None` and all `bool` parameters set to false
    pub fn new(user_id: i64) -> Self {
        Self {
            user_id,
            incognito: false,
            prepared_link: None,
        }
    }
}

impl CommandSyntax for ApiConnect {
    const COMMAND_BUF_SIZE: usize = 256;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_connect ");
        write!(buf, "{}", self.user_id).unwrap();
        if self.incognito {
            buf.push(' ');
            buf.push_str("incognito=");
            buf.push_str("on");
        }
        if let Some(prepared_link) = &self.prepared_link {
            buf.push(' ');
            prepared_link.append_command_syntax(buf);
        }
    }
}

/// ### Connection commands
///
/// These commands may be used to create connections. Most bots do not need to use them - bot users will connect via bot address with auto-accept enabled.
///
/// ----
///
/// Connect via SimpleX link or name as string in the active user profile.
///
/// *Network usage*: interactive.
///
/// *Syntax:*
///
/// ```
/// /connect[ <connTarget_>]
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct Connect {
    pub incognito: bool,
    pub conn_target: Option<String>,
}

impl Connect {
    /// Creates a command with all `Option` parameters set to `None` and all `bool` parameters set to false
    pub fn new() -> Self {
        Self {
            incognito: false,
            conn_target: None,
        }
    }
}

impl CommandSyntax for Connect {
    const COMMAND_BUF_SIZE: usize = 64;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/connect");
        if let Some(conn_target) = &self.conn_target {
            buf.push(' ');
            write!(buf, "{}", conn_target).unwrap();
        }
    }
}

/// ### Connection commands
///
/// These commands may be used to create connections. Most bots do not need to use them - bot users will connect via bot address with auto-accept enabled.
///
/// ----
///
/// Prepare contact chat from link data before connecting.
///
/// *Network usage*: no.
///
/// *Syntax:*
///
/// ```
/// /_prepare contact <userId> <str(connLink)>[ domain=<verifiedDomain>] <json(contactSLinkData)>
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiPrepareContact {
    pub user_id: i64,
    pub conn_link: CreatedConnLink,
    pub verified_domain: Option<String>,
    pub contact_s_link_data: ContactShortLinkData,
}

impl ApiPrepareContact {
    /// Creates a command with all `Option` parameters set to `None` and all `bool` parameters set to false
    pub fn new(
        user_id: i64,
        conn_link: CreatedConnLink,
        contact_s_link_data: ContactShortLinkData,
    ) -> Self {
        Self {
            user_id,
            conn_link,
            verified_domain: None,
            contact_s_link_data,
        }
    }
}

impl CommandSyntax for ApiPrepareContact {
    const COMMAND_BUF_SIZE: usize = 1024;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_prepare ");
        buf.push_str("contact ");
        write!(buf, "{}", self.user_id).unwrap();
        buf.push(' ');
        self.conn_link.append_command_syntax(buf);
        if let Some(verified_domain) = &self.verified_domain {
            buf.push(' ');
            buf.push_str("domain=");
            write!(buf, "{}", verified_domain).unwrap();
        }
        buf.push(' ');
        // SAFETY: serde_json guarantees to produce valid UTF-8 sequences
        unsafe {
            serde_json::to_writer(buf.as_mut_vec(), &self.contact_s_link_data).unwrap();
        }
    }
}

/// ### Connection commands
///
/// These commands may be used to create connections. Most bots do not need to use them - bot users will connect via bot address with auto-accept enabled.
///
/// ----
///
/// Prepare group chat from link data before connecting.
///
/// *Network usage*: no.
///
/// *Syntax:*
///
/// ```
/// /_prepare group <userId> <str(connLinkContact)>[ direct=off][ domain=<verifiedDomain>] <json(groupSLinkData)>
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiPrepareGroup {
    pub user_id: i64,
    pub conn_link_contact: CreatedConnLink,
    pub direct: bool,
    pub verified_domain: Option<String>,
    pub group_s_link_data: GroupShortLinkData,
}

impl ApiPrepareGroup {
    /// Creates a command with all `Option` parameters set to `None` and all `bool` parameters set to false
    pub fn new(
        user_id: i64,
        conn_link_contact: CreatedConnLink,
        group_s_link_data: GroupShortLinkData,
    ) -> Self {
        Self {
            user_id,
            conn_link_contact,
            direct: false,
            verified_domain: None,
            group_s_link_data,
        }
    }
}

impl CommandSyntax for ApiPrepareGroup {
    const COMMAND_BUF_SIZE: usize = 1024;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_prepare ");
        buf.push_str("group ");
        write!(buf, "{}", self.user_id).unwrap();
        buf.push(' ');
        self.conn_link_contact.append_command_syntax(buf);
        if !self.direct {
            buf.push(' ');
            buf.push_str("direct=");
            buf.push_str("off");
        }
        if let Some(verified_domain) = &self.verified_domain {
            buf.push(' ');
            buf.push_str("domain=");
            write!(buf, "{}", verified_domain).unwrap();
        }
        buf.push(' ');
        // SAFETY: serde_json guarantees to produce valid UTF-8 sequences
        unsafe {
            serde_json::to_writer(buf.as_mut_vec(), &self.group_s_link_data).unwrap();
        }
    }
}

/// ### Connection commands
///
/// These commands may be used to create connections. Most bots do not need to use them - bot users will connect via bot address with auto-accept enabled.
///
/// ----
///
/// Connect to prepared contact.
///
/// *Network usage*: interactive.
///
/// *Syntax:*
///
/// ```
/// /_connect contact @<contactId>[ incognito=on][ json <json(msgContent_)>]
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiConnectPreparedContact {
    pub contact_id: i64,
    pub incognito: bool,
    pub msg_content: Option<MsgContent>,
}

impl ApiConnectPreparedContact {
    /// Creates a command with all `Option` parameters set to `None` and all `bool` parameters set to false
    pub fn new(contact_id: i64) -> Self {
        Self {
            contact_id,
            incognito: false,
            msg_content: None,
        }
    }
}

impl CommandSyntax for ApiConnectPreparedContact {
    const COMMAND_BUF_SIZE: usize = 1024;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_connect ");
        buf.push_str("contact ");
        buf.push('@');
        write!(buf, "{}", self.contact_id).unwrap();
        if self.incognito {
            buf.push(' ');
            buf.push_str("incognito=");
            buf.push_str("on");
        }
        if let Some(msg_content) = &self.msg_content {
            buf.push(' ');
            buf.push_str("json ");
            // SAFETY: serde_json guarantees to produce valid UTF-8 sequences
            unsafe {
                serde_json::to_writer(buf.as_mut_vec(), &msg_content).unwrap();
            }
        }
    }
}

/// ### Connection commands
///
/// These commands may be used to create connections. Most bots do not need to use them - bot users will connect via bot address with auto-accept enabled.
///
/// ----
///
/// Connect to prepared group.
///
/// *Network usage*: interactive.
///
/// *Syntax:*
///
/// ```
/// /_connect group #<groupId>[ incognito=on][ <str(ownerContact)>][ json <json(msgContent_)>]
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiConnectPreparedGroup {
    pub group_id: i64,
    pub incognito: bool,
    pub owner_contact: Option<GroupOwnerContact>,
    pub msg_content: Option<MsgContent>,
}

impl ApiConnectPreparedGroup {
    /// Creates a command with all `Option` parameters set to `None` and all `bool` parameters set to false
    pub fn new(group_id: i64) -> Self {
        Self {
            group_id,
            incognito: false,
            owner_contact: None,
            msg_content: None,
        }
    }
}

impl CommandSyntax for ApiConnectPreparedGroup {
    const COMMAND_BUF_SIZE: usize = 1024;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_connect ");
        buf.push_str("group ");
        buf.push('#');
        write!(buf, "{}", self.group_id).unwrap();
        if self.incognito {
            buf.push(' ');
            buf.push_str("incognito=");
            buf.push_str("on");
        }
        if let Some(owner_contact) = &self.owner_contact {
            buf.push(' ');
            owner_contact.append_command_syntax(buf);
        }
        if let Some(msg_content) = &self.msg_content {
            buf.push(' ');
            buf.push_str("json ");
            // SAFETY: serde_json guarantees to produce valid UTF-8 sequences
            unsafe {
                serde_json::to_writer(buf.as_mut_vec(), &msg_content).unwrap();
            }
        }
    }
}

/// ### Connection commands
///
/// These commands may be used to create connections. Most bots do not need to use them - bot users will connect via bot address with auto-accept enabled.
///
/// ----
///
/// Connect to existing contact via address in its profile.
///
/// *Network usage*: interactive.
///
/// *Syntax:*
///
/// ```
/// /_connect contact <userId>[ incognito=on] <contactId>
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiConnectContactViaAddress {
    pub user_id: i64,
    pub incognito: bool,
    pub contact_id: i64,
}

impl ApiConnectContactViaAddress {
    /// Creates a command with all `Option` parameters set to `None` and all `bool` parameters set to false
    pub fn new(user_id: i64, contact_id: i64) -> Self {
        Self {
            user_id,
            incognito: false,
            contact_id,
        }
    }
}

impl CommandSyntax for ApiConnectContactViaAddress {
    const COMMAND_BUF_SIZE: usize = 256;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_connect ");
        buf.push_str("contact ");
        write!(buf, "{}", self.user_id).unwrap();
        if self.incognito {
            buf.push(' ');
            buf.push_str("incognito=");
            buf.push_str("on");
        }
        buf.push(' ');
        write!(buf, "{}", self.contact_id).unwrap();
    }
}

/// ### Connection commands
///
/// These commands may be used to create connections. Most bots do not need to use them - bot users will connect via bot address with auto-accept enabled.
///
/// ----
///
/// Accept contact request.
///
/// *Network usage*: interactive.
///
/// *Syntax:*
///
/// ```
/// /_accept <contactReqId>
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiAcceptContact {
    pub contact_req_id: i64,
}

impl CommandSyntax for ApiAcceptContact {
    const COMMAND_BUF_SIZE: usize = 64;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_accept ");
        write!(buf, "{}", self.contact_req_id).unwrap();
    }
}

/// ### Connection commands
///
/// These commands may be used to create connections. Most bots do not need to use them - bot users will connect via bot address with auto-accept enabled.
///
/// ----
///
/// Reject contact request. The user who sent the request is **not notified**.
///
/// *Network usage*: no.
///
/// *Syntax:*
///
/// ```
/// /_reject <contactReqId>
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiRejectContact {
    pub contact_req_id: i64,
    pub notify: bool,
}

impl ApiRejectContact {
    /// Creates a command with all `Option` parameters set to `None` and all `bool` parameters set to false
    pub fn new(contact_req_id: i64) -> Self {
        Self {
            contact_req_id,
            notify: false,
        }
    }
}

impl CommandSyntax for ApiRejectContact {
    const COMMAND_BUF_SIZE: usize = 64;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_reject ");
        write!(buf, "{}", self.contact_req_id).unwrap();
    }
}

/// ### Chat commands
///
/// Commands to list and delete conversations.
///
/// ----
///
/// Get contacts.
///
/// *Network usage*: no.
///
/// *Syntax:*
///
/// ```
/// /_contacts <userId>
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiListContacts {
    pub user_id: i64,
}

impl CommandSyntax for ApiListContacts {
    const COMMAND_BUF_SIZE: usize = 64;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_contacts ");
        write!(buf, "{}", self.user_id).unwrap();
    }
}

/// ### Chat commands
///
/// Commands to list and delete conversations.
///
/// ----
///
/// Get groups.
///
/// *Network usage*: no.
///
/// *Syntax:*
///
/// ```
/// /_groups <userId>[ @<contactId_>][ <search>]
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiListGroups {
    pub user_id: i64,
    pub contact_id: Option<i64>,
    pub search: Option<String>,
}

impl ApiListGroups {
    /// Creates a command with all `Option` parameters set to `None` and all `bool` parameters set to false
    pub fn new(user_id: i64) -> Self {
        Self {
            user_id,
            contact_id: None,
            search: None,
        }
    }
}

impl CommandSyntax for ApiListGroups {
    const COMMAND_BUF_SIZE: usize = 256;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_groups ");
        write!(buf, "{}", self.user_id).unwrap();
        if let Some(contact_id) = &self.contact_id {
            buf.push(' ');
            buf.push('@');
            write!(buf, "{}", contact_id).unwrap();
        }
        if let Some(search) = &self.search {
            buf.push(' ');
            write!(buf, "{}", search).unwrap();
        }
    }
}

/// ### Chat commands
///
/// Commands to list and delete conversations.
///
/// ----
///
/// Get chat previews. Supports time-based pagination — use this instead of APIListContacts / APIListGroups when scanning at scale (those load every record into memory and fail on large databases).
///
/// *Network usage*: no.
///
/// *Syntax:*
///
/// ```
/// /_get chats <userId>[ pcc=on][ <str(pagination)>] <json(query)>
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiGetChats {
    pub user_id: i64,
    pub pending_connections: bool,
    pub pagination: Option<PaginationByTime>,
    pub query: ChatListQuery,
}

impl ApiGetChats {
    /// Creates a command with all `Option` parameters set to `None` and all `bool` parameters set to false
    pub fn new(user_id: i64, query: ChatListQuery) -> Self {
        Self {
            user_id,
            pending_connections: false,
            pagination: None,
            query,
        }
    }
}

impl CommandSyntax for ApiGetChats {
    const COMMAND_BUF_SIZE: usize = 1024;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_get ");
        buf.push_str("chats ");
        write!(buf, "{}", self.user_id).unwrap();
        if self.pending_connections {
            buf.push(' ');
            buf.push_str("pcc=");
            buf.push_str("on");
        }
        if let Some(pagination) = &self.pagination {
            buf.push(' ');
            pagination.append_command_syntax(buf);
        }
        buf.push(' ');
        // SAFETY: serde_json guarantees to produce valid UTF-8 sequences
        unsafe {
            serde_json::to_writer(buf.as_mut_vec(), &self.query).unwrap();
        }
    }
}

/// ### Chat commands
///
/// Commands to list and delete conversations.
///
/// ----
///
/// Get chat messages.
///
/// *Network usage*: no.
///
/// *Syntax:*
///
/// ```
/// /_get chat <str(chatRef)>[ content=text|link|image|video|voice|file|report|chat] <str(chatPagination)>[ search=<search>]
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiGetChat {
    pub chat_ref: ChatRef,
    pub content_tag: Option<MsgContentTag>,
    pub chat_pagination: ChatPagination,
    pub search: Option<String>,
}

impl ApiGetChat {
    /// Creates a command with all `Option` parameters set to `None` and all `bool` parameters set to false
    pub fn new(chat_ref: ChatRef, chat_pagination: ChatPagination) -> Self {
        Self {
            chat_ref,
            content_tag: None,
            chat_pagination,
            search: None,
        }
    }
}

impl CommandSyntax for ApiGetChat {
    const COMMAND_BUF_SIZE: usize = 256;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_get ");
        buf.push_str("chat ");
        self.chat_ref.append_command_syntax(buf);
        if let Some(content_tag) = &self.content_tag {
            buf.push(' ');
            buf.push_str("content=");
            match content_tag {
                MsgContentTag::Text => {
                    buf.push_str("text");
                }
                MsgContentTag::Link => {
                    buf.push_str("link");
                }
                MsgContentTag::Image => {
                    buf.push_str("image");
                }
                MsgContentTag::Video => {
                    buf.push_str("video");
                }
                MsgContentTag::Voice => {
                    buf.push_str("voice");
                }
                MsgContentTag::File => {
                    buf.push_str("file");
                }
                MsgContentTag::Report => {
                    buf.push_str("report");
                }
                MsgContentTag::Chat => {
                    buf.push_str("chat");
                }
            }
        }
        buf.push(' ');
        self.chat_pagination.append_command_syntax(buf);
        if let Some(search) = &self.search {
            buf.push(' ');
            buf.push_str("search=");
            write!(buf, "{}", search).unwrap();
        }
    }
}

/// ### Chat commands
///
/// Commands to list and delete conversations.
///
/// ----
///
/// Mark messages as read.
///
/// *Network usage*: no.
///
/// *Syntax:*
///
/// ```
/// /_read chat items <str(chatRef)> <chatItemIds[0]>[,<chatItemIds[1]>...]
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiChatItemsRead {
    pub chat_ref: ChatRef,
    pub chat_item_ids: Vec<i64>,
}

impl CommandSyntax for ApiChatItemsRead {
    const COMMAND_BUF_SIZE: usize = 256;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_read ");
        buf.push_str("chat ");
        buf.push_str("items ");
        self.chat_ref.append_command_syntax(buf);
        buf.push(' ');
        let mut iter = self.chat_item_ids.iter();
        if let Some(el) = iter.next() {
            write!(buf, "{el}").unwrap();
        }
        for el in iter {
            buf.push(',');
            write!(buf, "{el}").unwrap();
        }
    }
}

/// ### Chat commands
///
/// Commands to list and delete conversations.
///
/// ----
///
/// Get contact information.
///
/// *Network usage*: no.
///
/// *Syntax:*
///
/// ```
/// /_info @<contactId>
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiContactInfo {
    pub contact_id: i64,
}

impl CommandSyntax for ApiContactInfo {
    const COMMAND_BUF_SIZE: usize = 64;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_info ");
        buf.push('@');
        write!(buf, "{}", self.contact_id).unwrap();
    }
}

/// ### Chat commands
///
/// Commands to list and delete conversations.
///
/// ----
///
/// Get message information.
///
/// *Network usage*: no.
///
/// *Syntax:*
///
/// ```
/// /_get item info <str(chatRef)> <chatItemId>
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiGetChatItemInfo {
    pub chat_ref: ChatRef,
    pub chat_item_id: i64,
}

impl CommandSyntax for ApiGetChatItemInfo {
    const COMMAND_BUF_SIZE: usize = 64;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_get ");
        buf.push_str("item ");
        buf.push_str("info ");
        self.chat_ref.append_command_syntax(buf);
        buf.push(' ');
        write!(buf, "{}", self.chat_item_id).unwrap();
    }
}

/// ### Chat commands
///
/// Commands to list and delete conversations.
///
/// ----
///
/// Delete chat.
///
/// *Network usage*: background.
///
/// *Syntax:*
///
/// ```
/// /_delete <str(chatRef)> <str(chatDeleteMode)>
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiDeleteChat {
    pub chat_ref: ChatRef,
    pub chat_delete_mode: ChatDeleteMode,
}

impl CommandSyntax for ApiDeleteChat {
    const COMMAND_BUF_SIZE: usize = 64;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_delete ");
        self.chat_ref.append_command_syntax(buf);
        buf.push(' ');
        self.chat_delete_mode.append_command_syntax(buf);
    }
}

/// ### Chat commands
///
/// Commands to list and delete conversations.
///
/// ----
///
/// Set group custom data.
///
/// *Network usage*: no.
///
/// *Syntax:*
///
/// ```
/// /_set custom #<groupId>[ <json(customData)>]
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiSetGroupCustomData {
    pub group_id: i64,
    pub custom_data: Option<JsonObject>,
}

impl ApiSetGroupCustomData {
    /// Creates a command with all `Option` parameters set to `None` and all `bool` parameters set to false
    pub fn new(group_id: i64) -> Self {
        Self {
            group_id,
            custom_data: None,
        }
    }
}

impl CommandSyntax for ApiSetGroupCustomData {
    const COMMAND_BUF_SIZE: usize = 1024;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_set ");
        buf.push_str("custom ");
        buf.push('#');
        write!(buf, "{}", self.group_id).unwrap();
        if let Some(custom_data) = &self.custom_data {
            buf.push(' ');
            // SAFETY: serde_json guarantees to produce valid UTF-8 sequences
            unsafe {
                serde_json::to_writer(buf.as_mut_vec(), &custom_data).unwrap();
            }
        }
    }
}

/// ### Chat commands
///
/// Commands to list and delete conversations.
///
/// ----
///
/// Set contact custom data.
///
/// *Network usage*: no.
///
/// *Syntax:*
///
/// ```
/// /_set custom @<contactId>[ <json(customData)>]
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiSetContactCustomData {
    pub contact_id: i64,
    pub custom_data: Option<JsonObject>,
}

impl ApiSetContactCustomData {
    /// Creates a command with all `Option` parameters set to `None` and all `bool` parameters set to false
    pub fn new(contact_id: i64) -> Self {
        Self {
            contact_id,
            custom_data: None,
        }
    }
}

impl CommandSyntax for ApiSetContactCustomData {
    const COMMAND_BUF_SIZE: usize = 1024;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_set ");
        buf.push_str("custom ");
        buf.push('@');
        write!(buf, "{}", self.contact_id).unwrap();
        if let Some(custom_data) = &self.custom_data {
            buf.push(' ');
            // SAFETY: serde_json guarantees to produce valid UTF-8 sequences
            unsafe {
                serde_json::to_writer(buf.as_mut_vec(), &custom_data).unwrap();
            }
        }
    }
}

/// ### Chat commands
///
/// Commands to list and delete conversations.
///
/// ----
///
/// Set auto-accept member contacts.
///
/// *Network usage*: no.
///
/// *Syntax:*
///
/// ```
/// /_set accept member contacts <userId> on|off
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiSetUserAutoAcceptMemberContacts {
    pub user_id: i64,
    pub on_off: bool,
}

impl ApiSetUserAutoAcceptMemberContacts {
    /// Creates a command with all `Option` parameters set to `None` and all `bool` parameters set to false
    pub fn new(user_id: i64) -> Self {
        Self {
            user_id,
            on_off: false,
        }
    }
}

impl CommandSyntax for ApiSetUserAutoAcceptMemberContacts {
    const COMMAND_BUF_SIZE: usize = 64;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_set ");
        buf.push_str("accept ");
        buf.push_str("member ");
        buf.push_str("contacts ");
        write!(buf, "{}", self.user_id).unwrap();
        buf.push(' ');
        if self.on_off {
            buf.push_str("on");
        } else {
            buf.push_str("off");
        }
    }
}

/// ### Chat commands
///
/// Commands to list and delete conversations.
///
/// ----
///
/// Set auto-accept group invitations.
///
/// *Network usage*: no.
///
/// *Syntax:*
///
/// ```
/// /_set accept group invitations <userId> on|off
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiSetUserAutoAcceptGroupInvitations {
    pub user_id: i64,
    pub on_off: bool,
}

impl ApiSetUserAutoAcceptGroupInvitations {
    /// Creates a command with all `Option` parameters set to `None` and all `bool` parameters set to false
    pub fn new(user_id: i64) -> Self {
        Self {
            user_id,
            on_off: false,
        }
    }
}

impl CommandSyntax for ApiSetUserAutoAcceptGroupInvitations {
    const COMMAND_BUF_SIZE: usize = 64;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_set ");
        buf.push_str("accept ");
        buf.push_str("group ");
        buf.push_str("invitations ");
        write!(buf, "{}", self.user_id).unwrap();
        buf.push(' ');
        if self.on_off {
            buf.push_str("on");
        } else {
            buf.push_str("off");
        }
    }
}

/// ### User profile commands
///
/// Most bots don't need to use these commands, as bot profile can be configured manually via CLI or desktop client. These commands can be used by bots that need to manage multiple user profiles (e.g., the profiles of support agents).
///
/// ----
///
/// Get active user profile.
///
/// *Network usage*: no.
///
/// *Syntax:*
///
/// ```
/// /user
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ShowActiveUser {}

impl CommandSyntax for ShowActiveUser {
    const COMMAND_BUF_SIZE: usize = 0;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/user");
    }
}

/// ### User profile commands
///
/// Most bots don't need to use these commands, as bot profile can be configured manually via CLI or desktop client. These commands can be used by bots that need to manage multiple user profiles (e.g., the profiles of support agents).
///
/// ----
///
/// Create new user profile.
///
/// *Network usage*: no.
///
/// *Syntax:*
///
/// ```
/// /_create user <json(newUser)>
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct CreateActiveUser {
    pub new_user: NewUser,
}

impl CommandSyntax for CreateActiveUser {
    const COMMAND_BUF_SIZE: usize = 1024;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_create ");
        buf.push_str("user ");
        // SAFETY: serde_json guarantees to produce valid UTF-8 sequences
        unsafe {
            serde_json::to_writer(buf.as_mut_vec(), &self.new_user).unwrap();
        }
    }
}

/// ### User profile commands
///
/// Most bots don't need to use these commands, as bot profile can be configured manually via CLI or desktop client. These commands can be used by bots that need to manage multiple user profiles (e.g., the profiles of support agents).
///
/// ----
///
/// Get all user profiles.
///
/// *Network usage*: no.
///
/// *Syntax:*
///
/// ```
/// /users
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ListUsers {}

impl CommandSyntax for ListUsers {
    const COMMAND_BUF_SIZE: usize = 0;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/users");
    }
}

/// ### User profile commands
///
/// Most bots don't need to use these commands, as bot profile can be configured manually via CLI or desktop client. These commands can be used by bots that need to manage multiple user profiles (e.g., the profiles of support agents).
///
/// ----
///
/// Set active user profile.
///
/// *Network usage*: no.
///
/// *Syntax:*
///
/// ```
/// /_user <userId>[ <json(viewPwd)>]
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiSetActiveUser {
    pub user_id: i64,
    pub view_pwd: Option<String>,
}

impl ApiSetActiveUser {
    /// Creates a command with all `Option` parameters set to `None` and all `bool` parameters set to false
    pub fn new(user_id: i64) -> Self {
        Self {
            user_id,
            view_pwd: None,
        }
    }
}

impl CommandSyntax for ApiSetActiveUser {
    const COMMAND_BUF_SIZE: usize = 1024;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_user ");
        write!(buf, "{}", self.user_id).unwrap();
        if let Some(view_pwd) = &self.view_pwd {
            buf.push(' ');
            // SAFETY: serde_json guarantees to produce valid UTF-8 sequences
            unsafe {
                serde_json::to_writer(buf.as_mut_vec(), &view_pwd).unwrap();
            }
        }
    }
}

/// ### User profile commands
///
/// Most bots don't need to use these commands, as bot profile can be configured manually via CLI or desktop client. These commands can be used by bots that need to manage multiple user profiles (e.g., the profiles of support agents).
///
/// ----
///
/// Delete user profile.
///
/// *Network usage*: background.
///
/// *Syntax:*
///
/// ```
/// /_delete user <userId> del_smp=on|off[ <json(viewPwd)>]
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiDeleteUser {
    pub user_id: i64,
    pub del_smp_queues: bool,
    pub view_pwd: Option<String>,
}

impl ApiDeleteUser {
    /// Creates a command with all `Option` parameters set to `None` and all `bool` parameters set to false
    pub fn new(user_id: i64) -> Self {
        Self {
            user_id,
            del_smp_queues: false,
            view_pwd: None,
        }
    }
}

impl CommandSyntax for ApiDeleteUser {
    const COMMAND_BUF_SIZE: usize = 1024;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_delete ");
        buf.push_str("user ");
        write!(buf, "{}", self.user_id).unwrap();
        buf.push(' ');
        buf.push_str("del_smp=");
        if self.del_smp_queues {
            buf.push_str("on");
        } else {
            buf.push_str("off");
        }
        if let Some(view_pwd) = &self.view_pwd {
            buf.push(' ');
            // SAFETY: serde_json guarantees to produce valid UTF-8 sequences
            unsafe {
                serde_json::to_writer(buf.as_mut_vec(), &view_pwd).unwrap();
            }
        }
    }
}

/// ### User profile commands
///
/// Most bots don't need to use these commands, as bot profile can be configured manually via CLI or desktop client. These commands can be used by bots that need to manage multiple user profiles (e.g., the profiles of support agents).
///
/// ----
///
/// Update user profile.
///
/// *Network usage*: background.
///
/// *Syntax:*
///
/// ```
/// /_profile <userId> <json(profile)>
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiUpdateProfile {
    pub user_id: i64,
    pub profile: Profile,
}

impl CommandSyntax for ApiUpdateProfile {
    const COMMAND_BUF_SIZE: usize = 1024;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_profile ");
        write!(buf, "{}", self.user_id).unwrap();
        buf.push(' ');
        // SAFETY: serde_json guarantees to produce valid UTF-8 sequences
        unsafe {
            serde_json::to_writer(buf.as_mut_vec(), &self.profile).unwrap();
        }
    }
}

/// ### User profile commands
///
/// Most bots don't need to use these commands, as bot profile can be configured manually via CLI or desktop client. These commands can be used by bots that need to manage multiple user profiles (e.g., the profiles of support agents).
///
/// ----
///
/// Configure chat preference overrides for the contact.
///
/// *Network usage*: background.
///
/// *Syntax:*
///
/// ```
/// /_set prefs @<contactId> <json(preferences)>
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiSetContactPrefs {
    pub contact_id: i64,
    pub preferences: Preferences,
}

impl CommandSyntax for ApiSetContactPrefs {
    const COMMAND_BUF_SIZE: usize = 1024;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_set ");
        buf.push_str("prefs ");
        buf.push('@');
        write!(buf, "{}", self.contact_id).unwrap();
        buf.push(' ');
        // SAFETY: serde_json guarantees to produce valid UTF-8 sequences
        unsafe {
            serde_json::to_writer(buf.as_mut_vec(), &self.preferences).unwrap();
        }
    }
}

/// ### Service commands
///
/// Bots with a double ratchet address can answer service requests.
///
/// ----
///
/// Send a reply to a received service request. Returns the connection ID that correlates the reply delivery event.
///
/// *Network usage*: background.
///
/// *Syntax:*
///
/// ```
/// /_service_response <userId> <requestId> <json(responseData)>
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiSendServiceResponse {
    pub user_id: i64,
    pub request_id: String,
    pub response_data: JsonObject,
}

impl CommandSyntax for ApiSendServiceResponse {
    const COMMAND_BUF_SIZE: usize = 1024;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_service_response ");
        write!(buf, "{}", self.user_id).unwrap();
        buf.push(' ');
        write!(buf, "{}", self.request_id).unwrap();
        buf.push(' ');
        // SAFETY: serde_json guarantees to produce valid UTF-8 sequences
        unsafe {
            serde_json::to_writer(buf.as_mut_vec(), &self.response_data).unwrap();
        }
    }
}

/// ### Chat management
///
/// These commands should not be used with CLI-based bots
///
/// ----
///
/// Start chat controller.
///
/// *Network usage*: no.
///
/// *Syntax:*
///
/// ```
/// /_start main=on|off[ snd_files=off][ service_requests=on]
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct StartChat {
    pub main_app: bool,
    pub enable_snd_files: bool,
    pub service_requests: bool,
}

impl StartChat {
    /// Creates a command with all `Option` parameters set to `None` and all `bool` parameters set to false
    pub fn new() -> Self {
        Self {
            main_app: false,
            enable_snd_files: false,
            service_requests: false,
        }
    }
}

impl CommandSyntax for StartChat {
    const COMMAND_BUF_SIZE: usize = 256;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_start ");
        buf.push_str("main=");
        if self.main_app {
            buf.push_str("on");
        } else {
            buf.push_str("off");
        }
        if !self.enable_snd_files {
            buf.push(' ');
            buf.push_str("snd_files=");
            buf.push_str("off");
        }
        if self.service_requests {
            buf.push(' ');
            buf.push_str("service_requests=");
            buf.push_str("on");
        }
    }
}

/// ### Chat management
///
/// These commands should not be used with CLI-based bots
///
/// ----
///
/// Stop chat controller.
///
/// *Network usage*: no.
///
/// *Syntax:*
///
/// ```
/// /_stop
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiStopChat {}

impl CommandSyntax for ApiStopChat {
    const COMMAND_BUF_SIZE: usize = 0;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_stop");
    }
}

/// ### Chat management
///
/// These commands should not be used with CLI-based bots
///
/// ----
///
/// Get network configuration.
///
/// *Network usage*: no.
///
/// *Syntax:*
///
/// ```
/// /network
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiGetNetworkConfig {}

impl CommandSyntax for ApiGetNetworkConfig {
    const COMMAND_BUF_SIZE: usize = 0;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/network");
    }
}

/// ### Chat management
///
/// These commands should not be used with CLI-based bots
///
/// ----
///
/// Set network configuration.
///
/// *Network usage*: background.
///
/// *Syntax:*
///
/// ```
/// /_network <json(networkConfig)>
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiSetNetworkConfig {
    pub network_config: NetworkConfig,
}

impl CommandSyntax for ApiSetNetworkConfig {
    const COMMAND_BUF_SIZE: usize = 1024;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_network ");
        // SAFETY: serde_json guarantees to produce valid UTF-8 sequences
        unsafe {
            serde_json::to_writer(buf.as_mut_vec(), &self.network_config).unwrap();
        }
    }
}

/// ### Chat management
///
/// These commands should not be used with CLI-based bots
///
/// ----
///
/// Get user servers and chat relays, grouped by operator.
///
/// *Network usage*: no.
///
/// *Syntax:*
///
/// ```
/// /_servers <userId>
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ApiGetUserServers {
    pub user_id: i64,
}

impl CommandSyntax for ApiGetUserServers {
    const COMMAND_BUF_SIZE: usize = 64;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/_servers ");
        write!(buf, "{}", self.user_id).unwrap();
    }
}

/// ### Remote control commands
///
/// Allows a bot to accept an incoming remote control session from a SimpleX Desktop client, giving the desktop live access to the bot's SimpleX instance.
///
/// ----
///
/// Connect to a remote controller using an OOB invitation link.
///
/// *Network usage*: interactive.
///
/// *Syntax:*
///
/// ```
/// /crc <remoteInvitation>
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct ConnectRemoteCtrl {
    pub remote_invitation: String,
}

impl CommandSyntax for ConnectRemoteCtrl {
    const COMMAND_BUF_SIZE: usize = 64;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/crc ");
        write!(buf, "{}", self.remote_invitation).unwrap();
    }
}

/// ### Remote control commands
///
/// Allows a bot to accept an incoming remote control session from a SimpleX Desktop client, giving the desktop live access to the bot's SimpleX instance.
///
/// ----
///
/// Verify the remote controller session code to complete the connection.
///
/// *Network usage*: no.
///
/// *Syntax:*
///
/// ```
/// /verify remote ctrl <sessionCode>
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "bon", derive(::bon::Builder))]
pub struct VerifyRemoteCtrlSession {
    pub session_code: String,
}

impl CommandSyntax for VerifyRemoteCtrlSession {
    const COMMAND_BUF_SIZE: usize = 64;

    fn append_command_syntax(&self, buf: &mut String) {
        buf.push_str("/verify ");
        buf.push_str("remote ");
        buf.push_str("ctrl ");
        write!(buf, "{}", self.session_code).unwrap();
    }
}

/// The kind of a command string
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CommandKind {
    /// [`ApiCreateMyAddress`]
    ApiCreateMyAddress,
    /// [`ApiDeleteMyAddress`]
    ApiDeleteMyAddress,
    /// [`ApiShowMyAddress`]
    ApiShowMyAddress,
    /// [`ApiSetProfileAddress`]
    ApiSetProfileAddress,
    /// [`ApiSetUserDomain`]
    ApiSetUserDomain,
    /// [`ApiSetAddressSettings`]
    ApiSetAddressSettings,
    /// [`ApiSendMessages`]
    ApiSendMessages,
    /// [`ApiUpdateChatItem`]
    ApiUpdateChatItem,
    /// [`ApiDeleteChatItem`]
    ApiDeleteChatItem,
    /// [`ApiDeleteMemberChatItem`]
    ApiDeleteMemberChatItem,
    /// [`ApiChatItemReaction`]
    ApiChatItemReaction,
    /// [`ApiShareMyAddress`]
    ApiShareMyAddress,
    /// [`ApiShareChatMsgContent`]
    ApiShareChatMsgContent,
    /// [`ReceiveFile`]
    ReceiveFile,
    /// [`CancelFile`]
    CancelFile,
    /// [`ApiAddMember`]
    ApiAddMember,
    /// [`ApiAddMemberViaGroup`]
    ApiAddMemberViaGroup,
    /// [`ApiJoinGroup`]
    ApiJoinGroup,
    /// [`ApiAcceptMember`]
    ApiAcceptMember,
    /// [`ApiMembersRole`]
    ApiMembersRole,
    /// [`ApiBlockMembersForAll`]
    ApiBlockMembersForAll,
    /// [`ApiRemoveMembers`]
    ApiRemoveMembers,
    /// [`ApiLeaveGroup`]
    ApiLeaveGroup,
    /// [`ApiListMembers`]
    ApiListMembers,
    /// [`ApiCreateMemberContact`]
    ApiCreateMemberContact,
    /// [`ApiSendMemberContactInvitation`]
    ApiSendMemberContactInvitation,
    /// [`ApiNewGroup`]
    ApiNewGroup,
    /// [`ApiNewPublicGroup`]
    ApiNewPublicGroup,
    /// [`ApiGetGroupRelays`]
    ApiGetGroupRelays,
    /// [`ApiAddGroupRelays`]
    ApiAddGroupRelays,
    /// [`ApiAllowRelayGroup`]
    ApiAllowRelayGroup,
    /// [`ApiUpdateGroupProfile`]
    ApiUpdateGroupProfile,
    /// [`ApiVerifyGroupDomain`]
    ApiVerifyGroupDomain,
    /// [`ApiCreateGroupLink`]
    ApiCreateGroupLink,
    /// [`ApiGroupLinkMemberRole`]
    ApiGroupLinkMemberRole,
    /// [`ApiDeleteGroupLink`]
    ApiDeleteGroupLink,
    /// [`ApiGetGroupLink`]
    ApiGetGroupLink,
    /// [`ApiAddContact`]
    ApiAddContact,
    /// [`ApiConnectPlan`]
    ApiConnectPlan,
    /// [`ApiConnect`]
    ApiConnect,
    /// [`Connect`]
    Connect,
    /// [`ApiPrepareContact`]
    ApiPrepareContact,
    /// [`ApiPrepareGroup`]
    ApiPrepareGroup,
    /// [`ApiConnectPreparedContact`]
    ApiConnectPreparedContact,
    /// [`ApiConnectPreparedGroup`]
    ApiConnectPreparedGroup,
    /// [`ApiConnectContactViaAddress`]
    ApiConnectContactViaAddress,
    /// [`ApiAcceptContact`]
    ApiAcceptContact,
    /// [`ApiRejectContact`]
    ApiRejectContact,
    /// [`ApiListContacts`]
    ApiListContacts,
    /// [`ApiListGroups`]
    ApiListGroups,
    /// [`ApiGetChats`]
    ApiGetChats,
    /// [`ApiGetChat`]
    ApiGetChat,
    /// [`ApiChatItemsRead`]
    ApiChatItemsRead,
    /// [`ApiContactInfo`]
    ApiContactInfo,
    /// [`ApiGetChatItemInfo`]
    ApiGetChatItemInfo,
    /// [`ApiDeleteChat`]
    ApiDeleteChat,
    /// [`ApiSetGroupCustomData`]
    ApiSetGroupCustomData,
    /// [`ApiSetContactCustomData`]
    ApiSetContactCustomData,
    /// [`ApiSetUserAutoAcceptMemberContacts`]
    ApiSetUserAutoAcceptMemberContacts,
    /// [`ApiSetUserAutoAcceptGroupInvitations`]
    ApiSetUserAutoAcceptGroupInvitations,
    /// [`ShowActiveUser`]
    ShowActiveUser,
    /// [`CreateActiveUser`]
    CreateActiveUser,
    /// [`ListUsers`]
    ListUsers,
    /// [`ApiSetActiveUser`]
    ApiSetActiveUser,
    /// [`ApiDeleteUser`]
    ApiDeleteUser,
    /// [`ApiUpdateProfile`]
    ApiUpdateProfile,
    /// [`ApiSetContactPrefs`]
    ApiSetContactPrefs,
    /// [`ApiSendServiceResponse`]
    ApiSendServiceResponse,
    /// [`StartChat`]
    StartChat,
    /// [`ApiStopChat`]
    ApiStopChat,
    /// [`ApiGetNetworkConfig`]
    ApiGetNetworkConfig,
    /// [`ApiSetNetworkConfig`]
    ApiSetNetworkConfig,
    /// [`ApiGetUserServers`]
    ApiGetUserServers,
    /// [`ConnectRemoteCtrl`]
    ConnectRemoteCtrl,
    /// [`VerifyRemoteCtrlSession`]
    VerifyRemoteCtrlSession,
}

impl CommandKind {
    /// Recognises a command string by its head. The arguments are not validated.
    pub fn of(cmd: &str) -> Option<Self> {
        Self::split_head(cmd).map(|(kind, _)| kind)
    }

    /// Reads the user id of a command string. Returns `None` if the command doesn't take one.
    pub fn user_id(cmd: &str) -> Option<i64> {
        let (kind, args) = Self::split_head(cmd)?;
        match kind {
            Self::ApiCreateMyAddress
            | Self::ApiDeleteMyAddress
            | Self::ApiShowMyAddress
            | Self::ApiSetProfileAddress
            | Self::ApiSetUserDomain
            | Self::ApiSetAddressSettings
            | Self::ApiNewGroup
            | Self::ApiNewPublicGroup
            | Self::ApiAddContact
            | Self::ApiConnectPlan
            | Self::ApiConnect
            | Self::ApiPrepareContact
            | Self::ApiPrepareGroup
            | Self::ApiConnectContactViaAddress
            | Self::ApiListContacts
            | Self::ApiListGroups
            | Self::ApiGetChats
            | Self::ApiSetUserAutoAcceptMemberContacts
            | Self::ApiSetUserAutoAcceptGroupInvitations
            | Self::ApiSetActiveUser
            | Self::ApiDeleteUser
            | Self::ApiUpdateProfile
            | Self::ApiSendServiceResponse
            | Self::ApiGetUserServers => args.trim_end().split(' ').next()?.parse().ok(),
            _ => None,
        }
    }

    fn split_head(cmd: &str) -> Option<(Self, &str)> {
        if let Some(args) = cmd.strip_prefix("/_set accept group invitations ") {
            return Some((Self::ApiSetUserAutoAcceptGroupInvitations, args));
        }
        if let Some(args) = cmd.strip_prefix("/_set accept member contacts ") {
            return Some((Self::ApiSetUserAutoAcceptMemberContacts, args));
        }
        if let Some(args) = cmd.strip_prefix("/_create member contact #") {
            return Some((Self::ApiCreateMemberContact, args));
        }
        if let Some(args) = cmd.strip_prefix("/_invite member contact @") {
            return Some((Self::ApiSendMemberContactInvitation, args));
        }
        if let Some(args) = cmd.strip_prefix("/_delete member item #") {
            return Some((Self::ApiDeleteMemberChatItem, args));
        }
        if let Some(args) = cmd.strip_prefix("/_share chat content ") {
            return Some((Self::ApiShareChatMsgContent, args));
        }
        if let Some(args) = cmd.strip_prefix("/verify remote ctrl ") {
            return Some((Self::VerifyRemoteCtrlSession, args));
        }
        if let Some(args) = cmd.strip_prefix("/_address_settings ") {
            return Some((Self::ApiSetAddressSettings, args));
        }
        if let Some(args) = cmd.strip_prefix("/_connect contact @") {
            return Some((Self::ApiConnectPreparedContact, args));
        }
        if let Some(args) = cmd.strip_prefix("/_service_response ") {
            return Some((Self::ApiSendServiceResponse, args));
        }
        if let Some(args) = cmd.strip_prefix("/_connect contact ") {
            return Some((Self::ApiConnectContactViaAddress, args));
        }
        if let Some(args) = cmd.strip_prefix("/_prepare contact ") {
            return Some((Self::ApiPrepareContact, args));
        }
        if let Some(args) = cmd.strip_prefix("/_profile_address ") {
            return Some((Self::ApiSetProfileAddress, args));
        }
        if let Some(args) = cmd.strip_prefix("/_read chat items ") {
            return Some((Self::ApiChatItemsRead, args));
        }
        if let Some(args) = cmd.strip_prefix("/_accept member #") {
            return Some((Self::ApiAcceptMember, args));
        }
        if let Some(args) = cmd.strip_prefix("/_connect group #") {
            return Some((Self::ApiConnectPreparedGroup, args));
        }
        if let Some(args) = cmd.strip_prefix("/_delete_address ") {
            return Some((Self::ApiDeleteMyAddress, args));
        }
        if let Some(args) = cmd.strip_prefix("/_group_profile #") {
            return Some((Self::ApiUpdateGroupProfile, args));
        }
        if let Some(args) = cmd.strip_prefix("/_set link role #") {
            return Some((Self::ApiGroupLinkMemberRole, args));
        }
        if let Some(args) = cmd.strip_prefix("/_verify domain #") {
            return Some((Self::ApiVerifyGroupDomain, args));
        }
        if let Some(args) = cmd.strip_prefix("/_get item info ") {
            return Some((Self::ApiGetChatItemInfo, args));
        }
        if let Some(args) = cmd.strip_prefix("/_prepare group ") {
            return Some((Self::ApiPrepareGroup, args));
        }
        if let Some(args) = cmd.strip_prefix("/_share address ") {
            return Some((Self::ApiShareMyAddress, args));
        }
        if let Some(args) = cmd.strip_prefix("/_connect plan ") {
            return Some((Self::ApiConnectPlan, args));
        }
        if let Some(args) = cmd.strip_prefix("/_create link #") {
            return Some((Self::ApiCreateGroupLink, args));
        }
        if let Some(args) = cmd.strip_prefix("/_delete link #") {
            return Some((Self::ApiDeleteGroupLink, args));
        }
        if let Some(args) = cmd.strip_prefix("/_member role #") {
            return Some((Self::ApiMembersRole, args));
        }
        if let Some(args) = cmd.strip_prefix("/_public group ") {
            return Some((Self::ApiNewPublicGroup, args));
        }
        if let Some(args) = cmd.strip_prefix("/_relay allow #") {
            return Some((Self::ApiAllowRelayGroup, args));
        }
        if let Some(args) = cmd.strip_prefix("/_show_address ") {
            return Some((Self::ApiShowMyAddress, args));
        }
        if let Some(args) = cmd.strip_prefix("/_add relays #") {
            return Some((Self::ApiAddGroupRelays, args));
        }
        if let Some(args) = cmd.strip_prefix("/_create user ") {
            return Some((Self::CreateActiveUser, args));
        }
        if let Some(args) = cmd.strip_prefix("/_delete item ") {
            return Some((Self::ApiDeleteChatItem, args));
        }
        if let Some(args) = cmd.strip_prefix("/_delete user ") {
            return Some((Self::ApiDeleteUser, args));
        }
        if let Some(args) = cmd.strip_prefix("/_get relays #") {
            return Some((Self::ApiGetGroupRelays, args));
        }
        if let Some(args) = cmd.strip_prefix("/_set custom #") {
            return Some((Self::ApiSetGroupCustomData, args));
        }
        if let Some(args) = cmd.strip_prefix("/_set custom @") {
            return Some((Self::ApiSetContactCustomData, args));
        }
        if let Some(args) = cmd.strip_prefix("/_update item ") {
            return Some((Self::ApiUpdateChatItem, args));
        }
        if let Some(args) = cmd.strip_prefix("/_set domain ") {
            return Some((Self::ApiSetUserDomain, args));
        }
        if let Some(args) = cmd.strip_prefix("/_set prefs @") {
            return Some((Self::ApiSetContactPrefs, args));
        }
        if let Some(args) = cmd.strip_prefix("/_start main=") {
            return Some((Self::StartChat, args));
        }
        if let Some(args) = cmd.strip_prefix("/_get chats ") {
            return Some((Self::ApiGetChats, args));
        }
        if let Some(args) = cmd.strip_prefix("/_get link #") {
            return Some((Self::ApiGetGroupLink, args));
        }
        if let Some(args) = cmd.strip_prefix("/_contacts ") {
            return Some((Self::ApiListContacts, args));
        }
        if let Some(args) = cmd.strip_prefix("/_get chat ") {
            return Some((Self::ApiGetChat, args));
        }
        if let Some(args) = cmd.strip_prefix("/_members #") {
            return Some((Self::ApiListMembers, args));
        }
        if let Some(args) = cmd.strip_prefix("/_reaction ") {
            return Some((Self::ApiChatItemReaction, args));
        }
        if let Some(args) = cmd.strip_prefix("/_address ") {
            return Some((Self::ApiCreateMyAddress, args));
        }
        if let Some(args) = cmd.strip_prefix("/_connect ") {
            let kind = if args
                .split_whitespace()
                .skip(1)
                .any(|arg| !arg.starts_with("incognito="))
            {
                Self::ApiConnect
            } else {
                Self::ApiAddContact
            };
            return Some((kind, args));
        }
        if let Some(args) = cmd.strip_prefix("/_network ") {
            return Some((Self::ApiSetNetworkConfig, args));
        }
        if let Some(args) = cmd.strip_prefix("/_profile ") {
            return Some((Self::ApiUpdateProfile, args));
        }
        if let Some(args) = cmd.strip_prefix("/_remove #") {
            return Some((Self::ApiRemoveMembers, args));
        }
        if let Some(args) = cmd.strip_prefix("/_servers ") {
            return Some((Self::ApiGetUserServers, args));
        }
        if let Some(args) = cmd.strip_prefix("/freceive ") {
            return Some((Self::ReceiveFile, args));
        }
        if let Some(args) = cmd.strip_prefix("/_accept ") {
            return Some((Self::ApiAcceptContact, args));
        }
        if let Some(args) = cmd.strip_prefix("/_block #") {
            return Some((Self::ApiBlockMembersForAll, args));
        }
        if let Some(args) = cmd.strip_prefix("/_delete ") {
            return Some((Self::ApiDeleteChat, args));
        }
        if let Some(args) = cmd.strip_prefix("/_groups ") {
            return Some((Self::ApiListGroups, args));
        }
        if let Some(args) = cmd.strip_prefix("/_leave #") {
            return Some((Self::ApiLeaveGroup, args));
        }
        if let Some(args) = cmd.strip_prefix("/_reject ") {
            return Some((Self::ApiRejectContact, args));
        }
        if let Some(args) = cmd.strip_prefix("/fcancel ") {
            return Some((Self::CancelFile, args));
        }
        if let Some(args) = cmd.strip_prefix("/_group ") {
            return Some((Self::ApiNewGroup, args));
        }
        if let Some(args) = cmd.strip_prefix("/_info @") {
            return Some((Self::ApiContactInfo, args));
        }
        if let Some(args) = cmd.strip_prefix("/_join #") {
            return Some((Self::ApiJoinGroup, args));
        }
        if let Some(args) = cmd.strip_prefix("/connect")
            && (args.is_empty() || args.starts_with(' '))
        {
            return Some((Self::Connect, args));
        }
        if cmd == "/network" {
            return Some((Self::ApiGetNetworkConfig, ""));
        }
        if let Some(args) = cmd.strip_prefix("/_add #") {
            let kind = if args
                .split(' ')
                .nth(1)
                .is_some_and(|arg| arg.starts_with('#'))
            {
                Self::ApiAddMemberViaGroup
            } else {
                Self::ApiAddMember
            };
            return Some((kind, args));
        }
        if let Some(args) = cmd.strip_prefix("/_send ") {
            return Some((Self::ApiSendMessages, args));
        }
        if let Some(args) = cmd.strip_prefix("/_user ") {
            return Some((Self::ApiSetActiveUser, args));
        }
        if cmd == "/_stop" {
            return Some((Self::ApiStopChat, ""));
        }
        if cmd == "/users" {
            return Some((Self::ListUsers, ""));
        }
        if let Some(args) = cmd.strip_prefix("/crc ") {
            return Some((Self::ConnectRemoteCtrl, args));
        }
        if cmd == "/user" {
            return Some((Self::ShowActiveUser, ""));
        }
        None
    }
}
