//! Tests against a real SimpleX instance, run on each backend

#[cfg(feature = "xftp")]
use futures::TryStreamExt as _;
#[cfg(feature = "xftp")]
use serde_json::Value;
use serde_json::json;
use simploxide_api_types::{NewUser, client_api::BadResponseError, commands::ApiDeleteUser};
use tokio::sync::{
    Notify,
    mpsc::{self, error::TryRecvError},
};

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use super::*;
use crate::bot::BotProfileSettings;
#[cfg(feature = "xftp")]
use crate::{id::FileId, xftp::XftpExt as _};

mod backend;

use backend::Backend;

const FARM: &str = "Farm";
/// Long, because all tests of a backend share resources, which some have to wait for
const DEADLINE: Duration = Duration::from_secs(120);

fn database_dir<B: Backend>(name: &str) -> String {
    format!("./test_db/farm/{}/{name}", B::NAME)
}

/// An instance with a default user named `user` and a new database
async fn new_instance<B: Backend>(name: &str, user: &str) -> (B::Client, EventStream<B::Event>) {
    let dir = database_dir::<B>(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    B::open(&dir, user).await
}

/// A farm with a new database. Each test uses its own `name`
async fn new_farm<B: Backend>(name: &str) -> InitFarm<B::Client, B::Event> {
    farm_with_older_user::<B>(name, FARM).await
}

/// A farm whose database had the user `user` before the farm was started
async fn farm_with_older_user<B: Backend>(name: &str, user: &str) -> InitFarm<B::Client, B::Event> {
    let (client, events) = new_instance::<B>(name, user).await;

    BotFarm::init(FARM, client, events).await.unwrap()
}

/// A real client that rejects the commands starting with `rejected`
#[derive(Clone)]
struct Rejecting<C> {
    client: C,
    rejected: &'static str,
}

impl<C: ClientApi> ClientApi for Rejecting<C> {
    type ResponseShape<'de, T: 'de + serde::Deserialize<'de>> = C::ResponseShape<'de, T>;
    type Error = C::Error;

    async fn send_raw(&self, command: String) -> Result<String, Self::Error> {
        if command.starts_with(self.rejected) {
            return Err(BadResponseError::Undocumented(Default::default()).into());
        }

        self.client.send_raw(command).await
    }
}

/// A real client that holds the first command starting with `stalled` until it is released
#[derive(Clone)]
struct Stalling<C> {
    client: C,
    stalled: &'static str,
    reached: Arc<Notify>,
    release: Arc<Notify>,
    was_stalled: Arc<AtomicBool>,
}

impl<C> Stalling<C> {
    fn new(client: C, stalled: &'static str) -> Self {
        Self {
            client,
            stalled,
            reached: Arc::new(Notify::new()),
            release: Arc::new(Notify::new()),
            was_stalled: Arc::default(),
        }
    }
}

impl<C: ClientApi> ClientApi for Stalling<C> {
    type ResponseShape<'de, T: 'de + serde::Deserialize<'de>> = C::ResponseShape<'de, T>;
    type Error = C::Error;

    async fn send_raw(&self, command: String) -> Result<String, Self::Error> {
        if command.starts_with(self.stalled) && !self.was_stalled.swap(true, Ordering::Relaxed) {
            self.reached.notify_one();
            self.release.notified().await;
        }

        self.client.send_raw(command).await
    }
}

/// A running farm with the prepared bot `Bob`, and a sender of its events
async fn farm_with_prepared_bot<B, C>(
    client: C,
) -> (RunningFarm<C, B::Event>, BotId, UnboundedSender<B::Event>)
where
    B: Backend,
    C: 'static + Clone + Send + ClientApi<Error: 'static + Send>,
{
    let (backend, events) = mpsc::unbounded_channel();
    let mut farm = BotFarm::init(FARM, client, EventStream::from(events))
        .await
        .unwrap();
    let bob = farm.prepare_bot(BotSettings::new("Bob")).await.unwrap();
    let (farm, general) = farm.run();
    tokio::spawn(general.discard());

    (farm, bob, backend)
}

fn event_of<B: Backend>(user_id: UserId) -> B::Event {
    B::event(json!({ "user": { "userId": user_id.raw() } }))
}

async fn has_event<P>(stream: EventStream<P>) -> bool {
    let mut receiver = stream.into_receiver();
    let event = tokio::time::timeout(DEADLINE, receiver.recv()).await;
    event.is_ok_and(|event| event.is_some())
}

/// A real client whose first command starting with `unanswered` runs, but never returns
#[derive(Clone)]
struct Unanswered<C> {
    client: C,
    unanswered: &'static str,
    ran: Arc<Notify>,
    was_unanswered: Arc<AtomicBool>,
}

impl<C> Unanswered<C> {
    fn new(client: C, unanswered: &'static str) -> Self {
        Self {
            client,
            unanswered,
            ran: Arc::default(),
            was_unanswered: Arc::default(),
        }
    }
}

impl<C: ClientApi<Error: Send>> ClientApi for Unanswered<C> {
    type ResponseShape<'de, T: 'de + serde::Deserialize<'de>> = C::ResponseShape<'de, T>;
    type Error = C::Error;

    async fn send_raw(&self, command: String) -> Result<String, Self::Error> {
        let is_unanswered = command.starts_with(self.unanswered)
            && !self.was_unanswered.swap(true, Ordering::Relaxed);
        let response = self.client.send_raw(command).await;

        if is_unanswered {
            self.ran.notify_one();
            std::future::pending::<()>().await;
        }

        response
    }
}

fn run<C, P>(farm: InitFarm<C, P>) -> RunningFarm<C, P>
where
    C: 'static + Send + ClientApi<Error: 'static + Send>,
    P: 'static + Send + EventParser,
{
    let (farm, events) = farm.run();
    tokio::spawn(events.discard());
    farm
}

fn new_user<B: Backend>(name: &str) -> NewUser {
    NewUser {
        profile: Some(Bot::<B::Client>::default_profile(name)),
        past_timestamp: false,
        user_chat_relay: false,
        client_service: false,
        undocumented: Default::default(),
    }
}

async fn a_bot_keeps_running_its_commands_after_it_created_a_user<B: Backend>() {
    let farm = run(new_farm::<B>("created_user").await);
    let (alice, _events) = farm.create_bot(BotSettings::new("Alice")).await.unwrap();
    alice.info().await.unwrap();

    alice
        .client()
        .create_active_user(new_user::<B>("Carol"))
        .await
        .unwrap();

    assert_eq!(
        alice.info().await.unwrap().user.profile.display_name,
        "Alice"
    );
}

async fn a_user_active_before_the_farm_user_was_created_can_be_prepared<B: Backend>() {
    let mut farm = farm_with_older_user::<B>("active_before_farm_user", "Alice").await;

    farm.prepare_bot(BotSettings::new("Alice")).await.unwrap();
}

async fn the_last_prepared_user_can_be_prepared_again_after_a_removal<B: Backend>() {
    let mut farm = new_farm::<B>("prepared_after_removal").await;
    let alice = farm.prepare_bot(BotSettings::new("Alice")).await.unwrap();
    farm.prepare_bot(BotSettings::new("Bob")).await.unwrap();

    farm.remove(alice).await.unwrap();

    farm.prepare_bot(BotSettings::new("Bob")).await.unwrap();
}

async fn a_removed_user_is_no_longer_listed<B: Backend>() {
    let mut farm = new_farm::<B>("removed_not_listed").await;
    let alice = farm.prepare_bot(BotSettings::new("Alice")).await.unwrap();

    farm.remove(alice).await.unwrap();

    assert!(farm.user("Alice").is_none());
}

async fn get_or_create_bot_returns_a_user_that_is_older_than_the_farm<B: Backend>() {
    let farm = farm_with_older_user::<B>("older_user_as_bot", "Alice").await;
    let older = UserId::from(farm.user("Alice").unwrap());
    let farm = run(farm);

    let (alice, _events) = farm
        .get_or_create_bot(BotSettings::new("Alice"))
        .await
        .unwrap();

    assert_eq!(alice.user_id(), older);
}

async fn create_bot_does_not_take_over_a_running_bot<B: Backend>() {
    let farm = run(new_farm::<B>("running_bot").await);
    let (_alice, events) = farm.create_bot(BotSettings::new("Alice")).await.unwrap();

    let result = farm.create_bot(BotSettings::new("Alice")).await;

    assert!(matches!(result, Err(CreateError::BotAlreadyTaken)));
    assert_eq!(
        events.into_receiver().try_recv().map(drop),
        Err(TryRecvError::Empty)
    );
}

async fn a_failed_promotion_leaves_a_ghost<B: Backend>() {
    let (client, events) = new_instance::<B>("failed_initialisation", "Alice").await;
    let client = Rejecting {
        client,
        rejected: "/_profile ",
    };
    let farm = BotFarm::init(FARM, client, events).await.unwrap();
    let older = UserId::from(farm.user("Alice").unwrap());
    let (farm, general) = farm.run();
    tokio::spawn(general.discard());

    assert!(farm.create_bot(BotSettings::new("Alice")).await.is_err());

    assert!(farm.ghost(older).is_some());
}

async fn one_of_two_concurrent_creations_of_the_same_user_gets_the_bot<B: Backend>() {
    let farm = run(farm_with_older_user::<B>("concurrent_creations", "Alice").await);

    let (first, second) = tokio::join!(
        farm.create_bot(BotSettings::new("Alice")),
        farm.create_bot(BotSettings::new("Alice")),
    );

    assert!(first.is_ok() != second.is_ok());
    let error = first.err().or(second.err());
    assert!(matches!(error, Some(CreateError::BotAlreadyTaken)));
}

/// SimpleX drops the `@`
const CORRECTED_NAME: &str = "@Bob";

async fn a_corrected_name_prepares_the_same_user_on_the_next_launch<B: Backend>() {
    let mut farm = farm_with_older_user::<B>("corrected_name_prepared", "Bob").await;
    let bob = UserId::from(farm.user("Bob").unwrap());

    let prepared = farm.prepare_bot(BotSettings::new(CORRECTED_NAME)).await;

    assert_eq!(UserId::from(prepared.unwrap()), bob);
}

async fn a_new_user_with_a_corrected_name_is_listed_under_it<B: Backend>() {
    let mut farm = new_farm::<B>("corrected_name_listed").await;

    farm.prepare_bot(BotSettings::new(CORRECTED_NAME))
        .await
        .unwrap();

    assert!(farm.user("Bob").is_some());
}

async fn a_bot_with_a_corrected_name_can_be_created_at_runtime<B: Backend>() {
    let farm = run(new_farm::<B>("corrected_name_created").await);

    let (bot, _events) = farm
        .create_bot(BotSettings::new(CORRECTED_NAME))
        .await
        .unwrap();

    assert_eq!(bot.info().await.unwrap().user.profile.display_name, "Bob");
}

async fn a_corrected_name_finds_the_older_user_at_runtime<B: Backend>() {
    let farm = farm_with_older_user::<B>("corrected_name_found", "Bob").await;
    let bob = UserId::from(farm.user("Bob").unwrap());
    let farm = run(farm);

    let (bot, _events) = farm
        .get_or_create_bot(BotSettings::new(CORRECTED_NAME))
        .await
        .unwrap();

    assert_eq!(bot.user_id(), bob);
}

async fn a_single_bot_with_a_corrected_name_launches_again<B: Backend>() {
    let (client, _events) = new_instance::<B>("corrected_name_single_bot", "Bob").await;

    let bot = Bot::init(client, BotSettings::new(CORRECTED_NAME)).await;

    assert!(bot.is_ok());
}

async fn a_new_user_whose_setup_fails_can_be_prepared_again<B: Backend>() {
    let (client, events) = new_instance::<B>("failed_new_user", FARM).await;
    let client = Rejecting {
        client,
        rejected: "/_address ",
    };
    let mut farm = BotFarm::init(FARM, client, events).await.unwrap();
    let with_address = BotSettings::new("Alice").auto_accept();
    assert!(farm.prepare_bot(with_address).await.is_err());

    let retry = farm.prepare_bot(BotSettings::new("Alice")).await;

    assert!(retry.is_ok());
}

async fn a_failed_preparation_keeps_the_cached_profile<B: Backend>() {
    let (client, events) = new_instance::<B>("failed_existing_user", "Alice").await;
    let client = Rejecting {
        client,
        rejected: "/_profile ",
    };
    let mut farm = BotFarm::init(FARM, client, events).await.unwrap();
    let new_bio = BotSettings::new("Alice").with_bio("A new bio");

    assert!(farm.prepare_bot(new_bio).await.is_err());

    assert_eq!(farm.user("Alice").unwrap().profile.display_name, "Alice");
}

/// Creates `Alice` and checks that `Bob` receives events while the address is being created
async fn assert_events_flow_during_setup<B: Backend>(client: B::Client) {
    let client = Stalling::new(client, "/_address ");
    let reached = client.reached.clone();
    let (farm, bob, backend) = farm_with_prepared_bot::<B, _>(client).await;
    let (_bob, bob_events) = farm.take_bot(bob);

    let creating = farm.clone();
    let mut creation = tokio::spawn(async move {
        let with_address = BotSettings::new("Alice").auto_accept();
        creating.create_bot(with_address).await.map(drop)
    });
    tokio::select! {
        result = &mut creation => panic!("The creation ended early: {result:?}"),
        _ = reached.notified() => (),
        _ = tokio::time::sleep(DEADLINE) => panic!("The address was never requested"),
    }
    backend.send(event_of::<B>(bob.into())).unwrap();

    assert!(has_event(bob_events).await);
}

async fn bots_receive_events_while_a_new_bot_is_being_set_up<B: Backend>() {
    let (client, _events) = new_instance::<B>("events_during_setup", FARM).await;

    assert_events_flow_during_setup::<B>(client).await;
}

async fn bots_receive_events_while_an_older_user_is_being_set_up<B: Backend>() {
    let (client, _events) = new_instance::<B>("events_during_older_setup", "Alice").await;

    assert_events_flow_during_setup::<B>(client).await;
}

async fn create_bot_keeps_the_events_of_a_prepared_bot<B: Backend>() {
    let (client, _events) = new_instance::<B>("prepared_events", FARM).await;
    let (farm, bob, backend) = farm_with_prepared_bot::<B, _>(client).await;
    backend.send(event_of::<B>(bob.into())).unwrap();
    // The event is buffered in the prepared bot once the router has seen it
    tokio::task::yield_now().await;

    let (_bot, events) = farm.create_bot(BotSettings::new("Bob")).await.unwrap();

    assert!(has_event(events).await);
}

async fn a_prepared_bot_can_still_be_taken_after_a_failed_creation<B: Backend>() {
    let (client, _events) = new_instance::<B>("prepared_failure", FARM).await;
    let client = Rejecting {
        client,
        rejected: "/_address ",
    };
    let (farm, bob, _backend) = farm_with_prepared_bot::<B, _>(client).await;

    let with_address = BotSettings::new("Bob").auto_accept();
    assert!(farm.create_bot(with_address).await.is_err());

    assert!(farm.take_bot_checked(bob).is_some());
}

async fn create_ghost_rejects_a_prepared_bot<B: Backend>() {
    let (client, _events) = new_instance::<B>("prepared_as_ghost", FARM).await;
    let (farm, _bob, _backend) = farm_with_prepared_bot::<B, _>(client).await;

    let result = farm.create_ghost(BotSettings::new("Bob")).await;

    assert!(matches!(result, Err(CreateError::GhostIsBot)));
}

async fn create_ghost_rejects_a_running_bot<B: Backend>() {
    let farm = run(new_farm::<B>("running_as_ghost").await);
    let _alice = farm.create_bot(BotSettings::new("Alice")).await.unwrap();

    let result = farm.create_ghost(BotSettings::new("Alice")).await;

    assert!(matches!(result, Err(CreateError::GhostIsBot)));
}

/// The default user of a new instance, which becomes the farm user
const FARM_USER_ID: i64 = 1;

async fn get_or_create_bot_rejects_the_farm_name<B: Backend>() {
    let farm = run(new_farm::<B>("farm_name_as_bot").await);

    let result = farm.get_or_create_bot(BotSettings::new(FARM)).await;

    assert!(matches!(result, Err(CreateError::FarmUser)));
}

async fn get_or_create_ghost_rejects_the_farm_name<B: Backend>() {
    let farm = run(new_farm::<B>("farm_name_as_ghost").await);

    let result = farm.get_or_create_ghost(BotSettings::new(FARM)).await;

    assert!(matches!(result, Err(CreateError::FarmUser)));
}

// SimpleX itself only protects the farm user while other users exist, so these farms have none

async fn the_farm_user_cannot_be_deleted<B: Backend>() {
    let farm = run(new_farm::<B>("farm_user_deleted").await);

    let result = farm.delete(UserId::from_raw(FARM_USER_ID)).await;

    assert!(result.is_err());
}

async fn the_farm_user_cannot_be_removed<B: Backend>() {
    let mut farm = new_farm::<B>("farm_user_removed").await;

    let result = farm.remove(UserId::from_raw(FARM_USER_ID)).await;

    assert!(result.is_err());
}

async fn create_bot_restarts_a_bot_whose_stream_was_dropped<B: Backend>() {
    let farm = run(new_farm::<B>("dropped_stream_create").await);
    drop(farm.create_bot(BotSettings::new("Alice")).await.unwrap());

    let restarted = farm.create_bot(BotSettings::new("Alice")).await;

    assert!(restarted.is_ok());
}

async fn get_or_create_bot_restarts_a_bot_whose_stream_was_dropped<B: Backend>() {
    let farm = run(new_farm::<B>("dropped_stream_get").await);
    drop(farm.create_bot(BotSettings::new("Alice")).await.unwrap());

    let restarted = farm.get_or_create_bot(BotSettings::new("Alice")).await;

    assert!(restarted.is_ok());
}

async fn a_bot_cannot_delete_the_farm_user_of_a_real_instance<B: Backend>() {
    let farm = run(new_farm::<B>("farm_user_deleted_by_bot").await);
    let (alice, _events) = farm.create_bot(BotSettings::new("Alice")).await.unwrap();

    let delete = ApiDeleteUser {
        user_id: FARM_USER_ID,
        del_smp_queues: true,
        view_pwd: None,
    };
    assert!(alice.client().api_delete_user(delete).await.is_err());

    assert!(farm.create_bot(BotSettings::new("Bob")).await.is_ok());
}

/// Cancels the creation of `Alice` while the `stalled` command runs. The released command runs
/// for real and would delay all tests if it used the network
async fn cancel_creation<B: Backend>(
    name: &str,
    stalled: &'static str,
) -> RunningFarm<Stalling<B::Client>, B::Event> {
    let (client, events) = new_instance::<B>(name, FARM).await;
    let client = Stalling::new(client, stalled);
    let (reached, release) = (client.reached.clone(), client.release.clone());
    let (farm, general) = BotFarm::init(FARM, client, events).await.unwrap().run();
    tokio::spawn(general.discard());

    let settings = BotSettings::new("Alice");
    tokio::select! {
        _ = farm.create_bot(settings) => unreachable!("The command is stalled"),
        _ = reached.notified() => (),
    }
    release.notify_one();

    farm
}

async fn a_bot_can_be_created_after_its_creation_was_cancelled<B: Backend>() {
    let farm = cancel_creation::<B>("cancelled_setup", "/_profile ").await;

    let retry = farm.create_bot(BotSettings::new("Alice")).await;

    assert!(retry.is_ok());
}

async fn a_user_created_through_a_bot_handle_can_be_claimed<B: Backend>() {
    let farm = run(new_farm::<B>("created_through_handle").await);
    let (alice, _events) = farm.create_bot(BotSettings::new("Alice")).await.unwrap();
    alice
        .client()
        .create_active_user(new_user::<B>("Carol"))
        .await
        .unwrap();

    let claimed = farm.get_or_create_bot(BotSettings::new("Carol")).await;

    assert!(claimed.is_ok());
}

async fn a_rejected_creation_changes_nothing<B: Backend>() {
    let farm = run(farm_with_older_user::<B>("rejected_creation", "Alice").await);
    let with_bio = |bio| BotSettings::new("Alice").with_bio(bio);

    let (first, second) = tokio::join!(
        farm.create_bot(with_bio("first")),
        farm.create_bot(with_bio("second")),
    );

    let (bot, _events) = first.unwrap();
    assert!(second.is_err());
    let profile = &bot.info().await.unwrap().user.profile;
    assert_eq!(profile.short_descr.as_deref(), Some("first"));
}

async fn the_second_of_two_concurrent_calls_for_a_new_name_finds_the_bot_taken<B: Backend>() {
    let farm = run(new_farm::<B>("concurrent_new_name").await);

    let (first, second) = tokio::join!(
        farm.get_or_create_bot(BotSettings::new("Alice")),
        farm.get_or_create_bot(BotSettings::new("Alice")),
    );

    assert!(first.is_ok());
    assert!(matches!(second, Err(CreateError::BotAlreadyTaken)));
}

/// SimpleX drops the `@`
const CORRECTED_FARM_NAME: &str = "@Farm";

async fn a_farm_with_a_corrected_name_finds_its_farm_user<B: Backend>() {
    let (client, events) = new_instance::<B>("corrected_farm_name", FARM).await;

    let farm = BotFarm::init(CORRECTED_FARM_NAME, client, events).await;

    assert_eq!(farm.unwrap().users_count(), 0);
}

async fn the_corrected_farm_name_is_reserved<B: Backend>() {
    let (client, events) = new_instance::<B>("corrected_farm_name_reserved", FARM).await;
    let mut farm = BotFarm::init(CORRECTED_FARM_NAME, client, events)
        .await
        .unwrap();

    let result = farm.prepare_bot(BotSettings::new(FARM)).await;

    assert!(matches!(result, Err(CreateError::FarmUser)));
}

async fn deleting_a_user_that_is_already_gone_ends_its_stream<B: Backend>() {
    let farm = run(new_farm::<B>("deleted_elsewhere").await);
    let (alice, events) = farm.create_bot(BotSettings::new("Alice")).await.unwrap();
    let (bob, _events) = farm.create_bot(BotSettings::new("Bob")).await.unwrap();
    let delete = ApiDeleteUser {
        user_id: alice.user_id().raw(),
        del_smp_queues: true,
        view_pwd: None,
    };
    bob.client().api_delete_user(delete).await.unwrap();

    assert!(farm.delete(alice.user_id()).await.is_err());

    let mut events = events.into_receiver();
    let end = tokio::time::timeout(DEADLINE, events.recv()).await;
    assert!(matches!(end, Ok(None)));
}

/// Settings of `name` with a full profile that has another display name
fn with_other_profile_name<B: Backend>(name: &str) -> BotSettings {
    let profile = Bot::<B::Client>::default_profile("Another");
    BotSettings::new(name).with_profile_settings(BotProfileSettings::FullProfile(profile))
}

async fn a_single_bot_with_another_name_in_its_profile_launches_twice<B: Backend>() {
    let (client, _events) = new_instance::<B>("other_profile_name_single", "Default").await;
    Bot::init(client.clone(), with_other_profile_name::<B>("Alice"))
        .await
        .unwrap();

    let second = Bot::init(client, with_other_profile_name::<B>("Alice")).await;

    assert!(second.is_ok());
}

async fn a_farm_bot_with_another_name_in_its_profile_is_prepared_twice<B: Backend>() {
    let mut farm = new_farm::<B>("other_profile_name_farm").await;
    farm.prepare_bot(with_other_profile_name::<B>("Alice"))
        .await
        .unwrap();

    let second = farm
        .prepare_bot(with_other_profile_name::<B>("Alice"))
        .await;

    assert!(second.is_ok());
}

async fn settings_with_only_preferences_reset_the_bio<B: Backend>() {
    let (client, _events) = new_instance::<B>("preferences_reset", "Alice").await;
    let with_bio = BotSettings::new("Alice").with_bio("A bio");
    Bot::init(client.clone(), with_bio).await.unwrap();
    let preferences = Bot::<B::Client>::default_preferences();
    let only_preferences = BotSettings::new("Alice")
        .with_profile_settings(BotProfileSettings::Preferences(preferences));

    let bot = Bot::init(client, only_preferences).await.unwrap();

    assert_eq!(bot.info().await.unwrap().user.profile.short_descr, None);
}

async fn a_rename_that_was_done_before_a_failure_is_cached<B: Backend>() {
    let (client, events) = new_instance::<B>("failed_after_rename", "Carl").await;
    let client = Rejecting {
        client,
        rejected: "/_address ",
    };
    let mut farm = BotFarm::init(FARM, client, events).await.unwrap();
    let rename = BotSettings::new(BotName::rename(["Carl"], "Kevin")).auto_accept();
    assert!(farm.prepare_bot(rename).await.is_err());

    let retry = farm.prepare_bot(BotSettings::new("Kevin")).await;

    assert!(retry.is_ok());
}

async fn concurrent_profile_updates_of_clones_are_all_kept<B: Backend>() {
    let (client, _events) = new_instance::<B>("concurrent_updates", "Alice").await;
    let bot = Bot::init(client, BotSettings::new("Alice")).await.unwrap();
    let clone = bot.clone();

    let (bio, full_name) = tokio::join!(bot.set_bio("A bio"), clone.set_full_name("Alice A"));
    bio.unwrap();
    full_name.unwrap();

    let info = bot.info().await.unwrap();
    assert_eq!(info.user.profile.short_descr.as_deref(), Some("A bio"));
    assert_eq!(info.user.profile.full_name, "Alice A");
}

/// Polls a call until it has started its work, and then leaves it unpolled. `select!` on a `&mut`
/// future and a busy `buffer_unordered` loop do the same
async fn poll_and_leave(call: &mut (impl Future + Unpin)) {
    for _ in 0..3 {
        assert!((&mut *call).now_or_never().is_none());
        tokio::task::yield_now().await;
    }
}

async fn a_creation_that_is_not_polled_does_not_block_other_creations<B: Backend>() {
    let farm = run(new_farm::<B>("unpolled_creation").await);
    let mut unpolled = Box::pin(farm.create_bot(BotSettings::new("Alice")));
    poll_and_leave(&mut unpolled).await;

    let other = farm.create_bot(BotSettings::new("Carol"));

    let other = tokio::time::timeout(DEADLINE, other).await;
    assert!(other.is_ok_and(|bot| bot.is_ok()));
}

async fn bots_receive_events_while_a_creation_is_not_polled<B: Backend>() {
    let (client, _events) = new_instance::<B>("unpolled_events", FARM).await;
    let (farm, bob, backend) = farm_with_prepared_bot::<B, _>(client).await;
    let (_bob, bob_events) = farm.take_bot(bob);
    let mut unpolled = Box::pin(farm.create_bot(BotSettings::new("Alice")));
    poll_and_leave(&mut unpolled).await;

    backend.send(event_of::<B>(bob.into())).unwrap();

    assert!(has_event(bob_events).await);
}

async fn a_cancelled_delete_still_ends_the_stream<B: Backend>() {
    // The real events, so that the streams don't end because their source did
    let (client, events) = new_instance::<B>("cancelled_delete", FARM).await;
    let client = Stalling::new(client, "/_delete user ");
    let (reached, release) = (client.reached.clone(), client.release.clone());
    let (farm, general) = BotFarm::init(FARM, client, events).await.unwrap().run();
    tokio::spawn(general.discard());
    let (alice, events) = farm.create_bot(BotSettings::new("Alice")).await.unwrap();

    tokio::select! {
        _ = farm.delete(alice.user_id()) => unreachable!("The command is stalled"),
        _ = reached.notified() => (),
    }
    release.notify_one();

    let end = tokio::time::timeout(DEADLINE, events.into_receiver().recv()).await;
    assert!(matches!(end, Ok(None)));
}

/// A farm whose first command starting with `unanswered` gets no answer
async fn farm_losing_an_answer<B: Backend>(
    name: &str,
    user: &str,
    unanswered: &'static str,
) -> (InitFarm<Unanswered<B::Client>, B::Event>, Arc<Notify>) {
    let (client, events) = new_instance::<B>(name, user).await;
    let client = Unanswered::new(client, unanswered);
    let ran = client.ran.clone();

    (BotFarm::init(FARM, client, events).await.unwrap(), ran)
}

/// Cancels `call` once its unanswered command has run
async fn cancel<F: Future>(call: F, ran: &Notify) {
    tokio::select! {
        _ = call => unreachable!("The command is never answered"),
        _ = ran.notified() => (),
    }
}

async fn a_user_can_be_prepared_after_its_creation_was_cancelled<B: Backend>() {
    let (mut farm, ran) = farm_losing_an_answer::<B>("lost_creation", FARM, "/_create user ").await;
    cancel(farm.prepare_bot(BotSettings::new("Alice")), &ran).await;

    let retry = farm.prepare_bot(BotSettings::new("Alice")).await;

    assert!(retry.is_ok());
}

async fn a_user_can_be_prepared_after_its_rename_was_cancelled<B: Backend>() {
    let (mut farm, ran) = farm_losing_an_answer::<B>("lost_rename", "Carl", "/_profile ").await;
    let rename = BotSettings::new(BotName::rename(["Carl"], "Kevin"));
    cancel(farm.prepare_bot(rename), &ran).await;

    let retry = farm.prepare_bot(BotSettings::new("Kevin")).await;

    assert!(retry.is_ok());
}

async fn a_name_can_be_prepared_after_the_removal_of_its_user_was_cancelled<B: Backend>() {
    let (mut farm, ran) = farm_losing_an_answer::<B>("lost_removal", FARM, "/_delete user ").await;
    let alice = farm.prepare_bot(BotSettings::new("Alice")).await.unwrap();
    cancel(farm.remove(alice), &ran).await;

    let retry = farm.prepare_bot(BotSettings::new("Alice")).await;

    assert!(retry.is_ok());
}

async fn a_failed_removal_of_a_user_that_is_gone_unlists_it<B: Backend>() {
    let (mut farm, ran) =
        farm_losing_an_answer::<B>("lost_removal_again", FARM, "/_delete user ").await;
    let alice = farm.prepare_bot(BotSettings::new("Alice")).await.unwrap();
    cancel(farm.remove(alice), &ran).await;

    assert!(farm.remove(alice).await.is_err());

    assert!(farm.user("Alice").is_none());
}

async fn profile_changes_of_two_handles_of_a_ghost_are_both_kept<B: Backend>() {
    let farm = run(new_farm::<B>("ghost_handles").await);
    let first = farm.create_ghost(BotSettings::new("Alice")).await.unwrap();
    let second = farm.ghost(first.user_id()).unwrap();

    let (bio, full_name) = tokio::join!(first.set_bio("A bio"), second.set_full_name("Alice A"));
    bio.unwrap();
    full_name.unwrap();

    let info = first.info().await.unwrap();
    assert_eq!(info.user.profile.short_descr.as_deref(), Some("A bio"));
    assert_eq!(info.user.profile.full_name, "Alice A");
}

/// `Alice` as a ghost of a running farm
async fn farm_with_ghost<B: Backend>(
    name: &str,
) -> (RunningFarm<B::Client, B::Event>, FarmGhost<B::Client>) {
    let farm = run(new_farm::<B>(name).await);
    let ghost = farm.create_ghost(BotSettings::new("Alice")).await.unwrap();

    (farm, ghost)
}

async fn bio_of<C: ClientApi>(bot: &Bot<C>) -> Option<String>
where
    C::Error: std::fmt::Debug,
{
    bot.info().await.unwrap().user.profile.short_descr.clone()
}

async fn create_bot_on_a_ghost_applies_the_settings<B: Backend>() {
    let (farm, _ghost) = farm_with_ghost::<B>("ghost_created_as_bot").await;
    let with_bio = BotSettings::new("Alice").with_bio("A bio");

    let (alice, _events) = farm.create_bot(with_bio).await.unwrap();

    assert_eq!(bio_of(&alice).await.as_deref(), Some("A bio"));
}

async fn get_or_create_bot_on_a_ghost_applies_the_settings<B: Backend>() {
    let (farm, _ghost) = farm_with_ghost::<B>("ghost_got_as_bot").await;
    let with_bio = BotSettings::new("Alice").with_bio("A bio");

    let (alice, _events) = farm.get_or_create_bot(with_bio).await.unwrap();

    assert_eq!(bio_of(&alice).await.as_deref(), Some("A bio"));
}

async fn a_promoted_ghost_receives_its_events<B: Backend>() {
    let (client, _events) = new_instance::<B>("promoted_events", FARM).await;
    let (farm, _bob, backend) = farm_with_prepared_bot::<B, _>(client).await;
    let ghost = farm.create_ghost(BotSettings::new("Alice")).await.unwrap();
    let alice = ghost.user_id();

    let (_alice, events) = farm.promote(ghost).await.unwrap();
    backend.send(event_of::<B>(alice)).unwrap();

    assert!(has_event(events).await);
}

async fn promote_keeps_the_profile<B: Backend>() {
    let (farm, ghost) = farm_with_ghost::<B>("promoted_profile").await;
    ghost.set_bio("Set at runtime").await.unwrap();

    let (alice, _events) = farm.promote(ghost).await.unwrap();

    assert_eq!(bio_of(&alice).await.as_deref(), Some("Set at runtime"));
}

async fn promote_returns_none_for_a_deleted_user<B: Backend>() {
    let (farm, ghost) = farm_with_ghost::<B>("promoted_deleted").await;
    farm.delete(ghost.user_id()).await.unwrap();

    assert!(farm.promote(ghost).await.is_none());
}

async fn promote_returns_none_for_a_bot<B: Backend>() {
    let (farm, ghost) = farm_with_ghost::<B>("promoted_twice").await;
    let old_handle = ghost.clone();
    let _alice = farm.promote(ghost).await.unwrap();

    assert!(farm.promote(old_handle).await.is_none());
}

async fn find_tells_a_bot<B: Backend>() {
    let farm = run(new_farm::<B>("found_bot").await);
    let (alice, _events) = farm.create_bot(BotSettings::new("Alice")).await.unwrap();

    let found = farm.find("Alice").await.unwrap();

    assert!(matches!(found, Some(FarmUser::Bot(id)) if UserId::from(id) == alice.user_id()));
}

async fn find_tells_a_ghost<B: Backend>() {
    let (farm, ghost) = farm_with_ghost::<B>("found_ghost").await;

    let found = farm.find("Alice").await.unwrap();

    assert!(matches!(found, Some(FarmUser::Ghost(found)) if found.user_id() == ghost.user_id()));
}

async fn find_returns_nothing_for_the_farm_user<B: Backend>() {
    let farm = run(new_farm::<B>("found_farm_user").await);

    assert!(farm.find(FARM).await.unwrap().is_none());
}

async fn a_cancelled_promotion_leaves_a_ghost<B: Backend>() {
    let (client, events) = new_instance::<B>("cancelled_promotion", "Alice").await;
    let client = Stalling::new(client, "/_profile ");
    let (reached, release) = (client.reached.clone(), client.release.clone());
    let (farm, general) = BotFarm::init(FARM, client, events).await.unwrap().run();
    tokio::spawn(general.discard());

    tokio::select! {
        _ = farm.create_bot(BotSettings::new("Alice")) => unreachable!("The command is stalled"),
        _ = reached.notified() => (),
    }
    release.notify_one();

    // Waits for the cancelled call, which holds the creation lock until it is done
    let found = farm.find("Alice").await.unwrap();
    assert!(matches!(found, Some(FarmUser::Ghost(_))));
}

async fn a_cancelled_creation_leaves_a_prepared_bot_to_be_taken<B: Backend>() {
    let (client, _events) = new_instance::<B>("cancelled_prepared", FARM).await;
    // The released command would create a real address, so it fails instead
    let client = Rejecting {
        client,
        rejected: "/_address ",
    };
    let client = Stalling::new(client, "/_address ");
    let (reached, release) = (client.reached.clone(), client.release.clone());
    let (farm, bob, _backend) = farm_with_prepared_bot::<B, _>(client).await;

    let with_address = BotSettings::new("Bob").auto_accept();
    tokio::select! {
        _ = farm.create_bot(with_address) => unreachable!("The command is stalled"),
        _ = reached.notified() => (),
    }
    release.notify_one();
    farm.find("Bob").await.unwrap();

    assert!(farm.take_bot_checked(bob).is_some());
}

/// A real client that accepts files without asking SimpleX
#[cfg(feature = "xftp")]
#[derive(Clone)]
struct Accepting<C> {
    client: C,
    answer: String,
    accepted: Arc<Notify>,
}

#[cfg(feature = "xftp")]
impl<C: ClientApi> ClientApi for Accepting<C> {
    type ResponseShape<'de, T: 'de + serde::Deserialize<'de>> = C::ResponseShape<'de, T>;
    type Error = C::Error;

    async fn send_raw(&self, command: String) -> Result<String, Self::Error> {
        if command.starts_with("/freceive ") {
            self.accepted.notify_one();
            return Ok(self.answer.clone());
        }

        self.client.send_raw(command).await
    }
}

#[cfg(feature = "xftp")]
const FILE_ID: i64 = 7;

/// A made-up response or event about the file [`FILE_ID`] of the user `user_id`
#[cfg(feature = "xftp")]
fn file_result(kind: &str, user_id: i64) -> Value {
    let allow = json!({ "allow": "no" });
    let user = json!({
        "userId": user_id, "agentUserId": user_id, "userContactId": user_id,
        "localDisplayName": "Alice", "activeOrder": 1,
        "profile": { "profileId": 1, "displayName": "Alice", "fullName": "", "localAlias": "" },
        "fullPreferences": {
            "timedMessages": allow, "fullDelete": allow, "reactions": allow, "voice": allow,
            "files": allow, "calls": allow, "sessions": allow, "commands": []
        },
    });
    let chat_item = json!({
        "chatInfo": { "type": "local", "noteFolder": {
            "noteFolderId": 1, "userId": user_id, "createdAt": "", "updatedAt": "", "chatTs": ""
        }},
        "chatItem": {
            "chatDir": { "type": "localRcv" },
            "meta": {
                "itemId": 1, "itemTs": "", "itemText": "", "itemStatus": { "type": "sndNew" },
                "createdAt": "", "updatedAt": ""
            },
            "content": { "type": "sndMsgContent", "msgContent": { "type": "text", "text": "" } },
            "mentions": {}, "reactions": [],
            "file": {
                "fileId": FILE_ID, "fileName": "file", "fileSize": 1,
                "fileStatus": { "type": "rcvComplete" }, "fileProtocol": "xftp"
            }
        }
    });

    json!({ "type": kind, "user": user, "chatItem": chat_item })
}

#[cfg(feature = "xftp")]
async fn a_download_of_a_ghost_completes_after_its_promotion<B: Backend>() {
    let (client, _events) = new_instance::<B>("promoted_download", FARM).await;
    let client = Accepting {
        client,
        answer: B::message(file_result("rcvFileAccepted", FARM_USER_ID)),
        accepted: Arc::default(),
    };
    let accepted = client.accepted.clone();
    let (farm, _bob, backend) = farm_with_prepared_bot::<B, _>(client).await;
    let ghost = farm.create_ghost(BotSettings::new("Alice")).await.unwrap();
    let (alice, handle) = (ghost.user_id(), ghost.clone());
    let download = tokio::spawn(async move {
        let file = FileId::from_raw(FILE_ID);
        handle.client().download_file(file).await.map(drop)
    });
    tokio::time::timeout(DEADLINE, accepted.notified())
        .await
        .unwrap();

    let (_alice, mut events) = farm.promote(ghost).await.unwrap();
    let complete = B::event(file_result("rcvFileComplete", alice.raw()));
    backend.send(complete).unwrap();
    // The download completes while the stream is polled
    let _ = tokio::time::timeout(DEADLINE, events.try_next()).await;

    let downloaded = tokio::time::timeout(DEADLINE, download).await;
    assert!(matches!(downloaded, Ok(Ok(Ok(())))));
}

async fn a_cancelled_delete_is_not_overtaken_by_a_later_call<B: Backend>() {
    let farm = run(new_farm::<B>("overtaken_delete").await);
    let (alice, events) = farm.create_bot(BotSettings::new("Alice")).await.unwrap();
    drop(events);
    let calls = farm.clone();

    tokio::spawn(async move {
        assert!(calls.delete(alice.user_id()).now_or_never().is_none());
        calls.create_bot(BotSettings::new("Alice")).await.map(drop)
    })
    .await
    .unwrap()
    .unwrap();

    assert!(farm.find("Alice").await.unwrap().is_some());
}

async fn a_profile_change_that_is_not_polled_does_not_block_the_farm<B: Backend>() {
    let (farm, ghost) = farm_with_ghost::<B>("unpolled_profile_change").await;
    let mut change = Box::pin(ghost.set_bio("A bio"));
    poll_and_leave(&mut change).await;
    let mut launch = Box::pin(farm.create_bot(BotSettings::new("Alice")));
    poll_and_leave(&mut launch).await;

    let other = farm.create_bot(BotSettings::new("Carol"));

    let other = tokio::time::timeout(DEADLINE, other).await;
    assert!(other.is_ok_and(|bot| bot.is_ok()));
}

async fn ghost_returns_a_handle_for_every_kind_of_ghost<B: Backend>() {
    let mut farm = farm_with_older_user::<B>("ghost_kinds", "Older").await;
    let older = UserId::from(farm.user("Older").unwrap());
    let prepared = farm
        .prepare_ghost(BotSettings::new("Prepared"))
        .await
        .unwrap();
    let farm = run(farm);
    let created = farm.create_ghost(BotSettings::new("Created")).await;
    let created = created.unwrap().user_id();

    for ghost in [older, prepared, created] {
        assert!(farm.ghost(ghost).is_some(), "{ghost}");
    }
}

async fn ghost_returns_a_handle_while_the_ghost_is_being_promoted<B: Backend>() {
    let (client, events) = new_instance::<B>("ghost_during_promotion", "Alice").await;
    let client = Stalling::new(client, "/_profile ");
    let (reached, release) = (client.reached.clone(), client.release.clone());
    let farm = BotFarm::init(FARM, client, events).await.unwrap();
    let alice = UserId::from(farm.user("Alice").unwrap());
    let (farm, general) = farm.run();
    tokio::spawn(general.discard());

    let promoting = farm.clone();
    let promotion = tokio::spawn(async move {
        let settings = BotSettings::new("Alice");
        promoting.create_bot(settings).await.map(drop)
    });
    tokio::time::timeout(DEADLINE, reached.notified())
        .await
        .unwrap();

    assert!(farm.ghost(alice).is_some());
    release.notify_one();
    promotion.await.unwrap().unwrap();
}

async fn ghost_returns_a_handle_for_a_promoted_ghost<B: Backend>() {
    let (farm, ghost) = farm_with_ghost::<B>("ghost_of_promoted").await;
    let alice = ghost.user_id();
    let _bot = farm.promote(ghost).await.unwrap();

    assert!(farm.ghost(alice).is_some());
}

async fn ghost_returns_a_handle_for_a_promoted_bot_that_was_restarted<B: Backend>() {
    let (farm, ghost) = farm_with_ghost::<B>("ghost_of_restarted").await;
    let alice = ghost.user_id();
    drop(farm.promote(ghost).await.unwrap());

    let _restarted = farm.create_bot(BotSettings::new("Alice")).await.unwrap();

    assert!(farm.ghost(alice).is_some());
}

async fn ghost_returns_a_handle_for_a_bot_whose_user_had_no_route<B: Backend>() {
    let farm = run(new_farm::<B>("ghost_without_route").await);
    let (alice, _events) = farm.create_bot(BotSettings::new("Alice")).await.unwrap();
    let carol = alice
        .client()
        .create_active_user(new_user::<B>("Carol"))
        .await;
    let carol = UserId::from(&carol.unwrap().user);

    let _bot = farm.create_bot(BotSettings::new("Carol")).await.unwrap();

    assert!(farm.ghost(carol).is_some());
}

async fn ghost_returns_none_for_a_prepared_bot<B: Backend>() {
    let mut farm = new_farm::<B>("ghost_of_prepared_bot").await;
    let bob = farm.prepare_bot(BotSettings::new("Bob")).await.unwrap();
    let farm = run(farm);

    assert!(farm.ghost(bob).is_none());
}

async fn ghost_returns_none_for_a_newly_created_bot<B: Backend>() {
    let farm = run(new_farm::<B>("ghost_of_new_bot").await);
    let (alice, _events) = farm.create_bot(BotSettings::new("Alice")).await.unwrap();

    assert!(farm.ghost(alice.user_id()).is_none());
}

async fn ghost_returns_none_without_a_user<B: Backend>() {
    const UNKNOWN_USER_ID: i64 = 999;

    let (farm, ghost) = farm_with_ghost::<B>("ghost_without_user").await;
    let deleted = ghost.user_id();
    farm.delete(deleted).await.unwrap();

    for user_id in [deleted.raw(), UNKNOWN_USER_ID, FARM_USER_ID] {
        assert!(farm.ghost(UserId::from_raw(user_id)).is_none(), "{user_id}");
    }
}

async fn a_launch_without_auto_accept_creates_no_address<B: Backend>() {
    let (client, _events) = new_instance::<B>("launch_without_address", "Alice").await;

    let bot = Bot::init(client, BotSettings::new("Alice")).await.unwrap();

    assert_eq!(bot.find_address().await.unwrap(), None);
}

async fn a_launch_does_not_wait_for_a_profile_change_in_progress<B: Backend>() {
    let (client, _events) = new_instance::<B>("launch_during_profile_change", "Alice").await;
    let bot = Bot::init(client, BotSettings::new("Alice")).await.unwrap();
    let _change = bot.profile_lock.lock().await;

    let launch = bot.apply(BotSettings::new("Alice"), None);

    let launch = tokio::time::timeout(DEADLINE, launch).await;
    assert!(launch.is_ok_and(|result| result.is_ok()));
}

async fn a_launch_holds_the_profile_lock_during_its_update<B: Backend>() {
    let (client, _events) = new_instance::<B>("launch_locks_profile", "Alice").await;
    let bot = Bot::init(client.clone(), BotSettings::new("Alice")).await;
    let client = Stalling::new(client, "/_profile ");
    let (reached, release) = (client.reached.clone(), client.release.clone());
    let bot = Bot::new(client, bot.unwrap().user_id(), Arc::default());

    let (launched, is_locked) = tokio::join!(bot.apply(BotSettings::new("Alice"), None), async {
        reached.notified().await;
        let is_locked = bot.profile_lock.try_lock().is_err();
        release.notify_one();
        is_locked
    });

    launched.unwrap();
    assert!(is_locked);
}

macro_rules! real_test {
    ([$($attribute:tt)*] $backend:ident $name:ident $(($($runtime:tt)*))?) => {
        #[tokio::test$(($($runtime)*))?]
        $($attribute)*
        async fn $name() {
            super::$name::<$backend>().await;
        }
    };
}

mod network;

/// Runs the listed tests on a backend. An unlisted test causes a warning about an unused function
macro_rules! real_tests {
    ($backend:ident, $attributes:tt) => {
        real_tests! {
            @each $backend, $attributes,
            a_bot_keeps_running_its_commands_after_it_created_a_user,
            a_user_active_before_the_farm_user_was_created_can_be_prepared,
            the_last_prepared_user_can_be_prepared_again_after_a_removal,
            a_removed_user_is_no_longer_listed,
            get_or_create_bot_returns_a_user_that_is_older_than_the_farm,
            create_bot_does_not_take_over_a_running_bot,
            a_failed_promotion_leaves_a_ghost,
            one_of_two_concurrent_creations_of_the_same_user_gets_the_bot,
            a_corrected_name_prepares_the_same_user_on_the_next_launch,
            a_new_user_with_a_corrected_name_is_listed_under_it,
            a_bot_with_a_corrected_name_can_be_created_at_runtime,
            a_corrected_name_finds_the_older_user_at_runtime,
            a_single_bot_with_a_corrected_name_launches_again,
            a_new_user_whose_setup_fails_can_be_prepared_again,
            a_failed_preparation_keeps_the_cached_profile,
            bots_receive_events_while_a_new_bot_is_being_set_up,
            bots_receive_events_while_an_older_user_is_being_set_up,
            create_bot_keeps_the_events_of_a_prepared_bot,
            a_prepared_bot_can_still_be_taken_after_a_failed_creation,
            create_ghost_rejects_a_prepared_bot,
            create_ghost_rejects_a_running_bot,
            get_or_create_bot_rejects_the_farm_name,
            get_or_create_ghost_rejects_the_farm_name,
            the_farm_user_cannot_be_deleted,
            the_farm_user_cannot_be_removed,
            create_bot_restarts_a_bot_whose_stream_was_dropped,
            get_or_create_bot_restarts_a_bot_whose_stream_was_dropped,
            a_bot_cannot_delete_the_farm_user_of_a_real_instance,
            a_bot_can_be_created_after_its_creation_was_cancelled,
            a_user_created_through_a_bot_handle_can_be_claimed,
            a_rejected_creation_changes_nothing,
            the_second_of_two_concurrent_calls_for_a_new_name_finds_the_bot_taken,
            a_farm_with_a_corrected_name_finds_its_farm_user,
            the_corrected_farm_name_is_reserved,
            deleting_a_user_that_is_already_gone_ends_its_stream,
            a_single_bot_with_another_name_in_its_profile_launches_twice,
            a_farm_bot_with_another_name_in_its_profile_is_prepared_twice,
            settings_with_only_preferences_reset_the_bio,
            a_rename_that_was_done_before_a_failure_is_cached,
            concurrent_profile_updates_of_clones_are_all_kept,
            a_creation_that_is_not_polled_does_not_block_other_creations,
            bots_receive_events_while_a_creation_is_not_polled,
            a_cancelled_delete_still_ends_the_stream,
            a_user_can_be_prepared_after_its_creation_was_cancelled,
            a_user_can_be_prepared_after_its_rename_was_cancelled,
            a_name_can_be_prepared_after_the_removal_of_its_user_was_cancelled,
            a_failed_removal_of_a_user_that_is_gone_unlists_it,
            profile_changes_of_two_handles_of_a_ghost_are_both_kept,
            create_bot_on_a_ghost_applies_the_settings,
            get_or_create_bot_on_a_ghost_applies_the_settings,
            a_promoted_ghost_receives_its_events,
            promote_keeps_the_profile,
            promote_returns_none_for_a_deleted_user,
            promote_returns_none_for_a_bot,
            find_tells_a_bot,
            find_tells_a_ghost,
            find_returns_nothing_for_the_farm_user,
            a_cancelled_promotion_leaves_a_ghost,
            a_cancelled_creation_leaves_a_prepared_bot_to_be_taken,
            #[cfg(feature = "xftp")]
            a_download_of_a_ghost_completes_after_its_promotion,
            // On a runtime worker the newest task runs first, which would reverse the order of the calls
            a_cancelled_delete_is_not_overtaken_by_a_later_call (flavor = "multi_thread", worker_threads = 1),
            a_profile_change_that_is_not_polled_does_not_block_the_farm,
            ghost_returns_a_handle_for_every_kind_of_ghost,
            ghost_returns_a_handle_while_the_ghost_is_being_promoted,
            ghost_returns_a_handle_for_a_promoted_ghost,
            ghost_returns_a_handle_for_a_promoted_bot_that_was_restarted,
            ghost_returns_a_handle_for_a_bot_whose_user_had_no_route,
            ghost_returns_none_for_a_prepared_bot,
            ghost_returns_none_for_a_newly_created_bot,
            ghost_returns_none_without_a_user,
            a_launch_without_auto_accept_creates_no_address,
            a_launch_does_not_wait_for_a_profile_change_in_progress,
            a_launch_holds_the_profile_lock_during_its_update,
        }
    };
    (
        @each $backend:ident, $attributes:tt,
        $($(#[$condition:meta])* $name:ident $(($($runtime:tt)*))?,)*
    ) => {
        $(
            $(#[$condition])*
            real_test! { $attributes $backend $name $(($($runtime)*))? }
        )*
    };
}

#[cfg(feature = "ffi")]
mod ffi {
    use super::backend::Ffi;

    real_tests!(Ffi, []);
}

#[cfg(feature = "cli")]
mod ws {
    use super::backend::Ws;

    real_tests!(Ws, [#[ignore = "Needs simplex-chat"]]);
}
