//! Tests that use the public SimpleX servers

use super::*;
use crate::{
    events::{ContactConnected, EventData, NewChatItems, ReceivedContactRequest},
    ext::FilterChatItems as _,
};

/// The next event of this type. Drops the others
async fn next<Ev: EventData, P>(stream: &mut EventStream<P>) -> Arc<Ev>
where
    P: EventParser<Error: std::fmt::Debug>,
{
    let event = tokio::time::timeout(DEADLINE, stream.wait_for::<Ev>()).await;
    let event = event.expect("The event never arrived").unwrap();
    event.expect("The stream ended")
}

async fn assert_receives<P>(stream: &mut EventStream<P>, text: &str)
where
    P: EventParser<Error: std::fmt::Debug>,
{
    loop {
        let messages: Arc<NewChatItems> = next(stream).await;
        let mut messages = messages.chat_items.filter_messages();

        if messages.any(|(_, message, _)| message.meta.item_text == text) {
            break;
        }
    }
}

/// Starts a farm on `client` that runs only the bot described by the `settings`
async fn launch<B: Backend>(
    client: &B::Client,
    events: EventStream<B::Event>,
    settings: BotSettings,
) -> (
    RunningFarm<B::Client, B::Event>,
    FarmBot<B::Client>,
    EventStream<B::Event>,
) {
    let mut farm = BotFarm::init(FARM, client.clone(), events).await.unwrap();
    let bot = farm.prepare_bot(settings).await.unwrap();
    let farm = run(farm);
    let (bot, events) = farm.take_bot(bot);

    (farm, bot, events)
}

/// Deletes the users, so that nothing stays on the servers
async fn clean_up<C, P>(farm: &RunningFarm<C, P>, users: &[UserId])
where
    C: 'static + ClientApi<Error: 'static + Send>,
    P: 'static + Send + EventParser,
{
    for user_id in users {
        farm.delete(*user_id).await.unwrap();
    }
}

async fn messages_arrive_before_and_after_a_promotion<B: Backend>() {
    let (client, events) = new_instance::<B>("network_promotion", FARM).await;
    let mut farm = BotFarm::init(FARM, client, events).await.unwrap();
    let alice = BotSettings::new("Alice").auto_accept();
    let alice = farm.prepare_bot(alice).await.unwrap();
    let bob = farm.prepare_ghost(BotSettings::new("Bob")).await.unwrap();
    let (farm, mut general) = farm.run();
    let (alice, mut alice_events) = farm.take_bot(alice);
    let ghost = farm.ghost(bob).unwrap();

    let address = alice.address().await.unwrap();
    ghost.initiate_connection(address).await.unwrap();
    let (to_bob, to_alice) = tokio::join!(
        next::<ContactConnected, _>(&mut alice_events),
        next::<ContactConnected, _>(&mut general),
    );
    let sent = alice.send_msg(&to_bob.contact, "To the ghost").await;
    sent.unwrap();
    assert_receives(&mut general, "To the ghost").await;

    let (bob, mut bob_events) = farm.promote(ghost).await.unwrap();
    let sent = alice.send_msg(&to_bob.contact, "To the bot").await;
    sent.unwrap();
    assert_receives(&mut bob_events, "To the bot").await;
    let sent = bob.send_msg(&to_alice.contact, "From the bot").await;
    sent.unwrap();
    assert_receives(&mut alice_events, "From the bot").await;

    clean_up(&farm, &[alice.user_id(), bob.user_id()]).await;
}

/// Launches `Alice` with auto accept, and then again with the `settings`. Returns the address of
/// the first launch too
async fn relaunch<B: Backend>(
    name: &str,
    settings: BotSettings,
) -> (
    String,
    RunningFarm<B::Client, B::Event>,
    FarmBot<B::Client>,
    EventStream<B::Event>,
) {
    let (client, events) = new_instance::<B>(name, FARM).await;
    let with_address = BotSettings::new("Alice").auto_accept_with("Welcome");
    let (farm, alice, alice_events) = launch::<B>(&client, events, with_address).await;
    let address = alice.address().await.unwrap();
    drop((farm, alice, alice_events));
    B::close(client).await;

    let (client, events) = B::open(&database_dir::<B>(name), FARM).await;
    let (farm, alice, alice_events) = launch::<B>(&client, events, settings).await;

    (address, farm, alice, alice_events)
}

async fn a_relaunch_without_auto_accept_keeps_the_address_and_accepts_by_hand<B: Backend>() {
    let settings = BotSettings::new("Alice");
    let (address, farm, alice, mut alice_events) =
        relaunch::<B>("network_relaunch_by_name", settings).await;
    assert_eq!(alice.address().await.unwrap(), address);

    let bob = BotSettings::new("Bob");
    let (bob, mut bob_events) = farm.create_bot(bob).await.unwrap();
    bob.initiate_connection(address).await.unwrap();
    let request: Arc<ReceivedContactRequest> = next(&mut alice_events).await;
    let accepted = alice.accept_contact(&request.contact_request).await;
    accepted.unwrap();

    tokio::join!(
        next::<ContactConnected, _>(&mut alice_events),
        next::<ContactConnected, _>(&mut bob_events),
    );
    clean_up(&farm, &[alice.user_id(), bob.user_id()]).await;
}

async fn a_relaunch_with_auto_accept_keeps_the_address_and_accepts<B: Backend>() {
    let settings = BotSettings::new("Alice").auto_accept();
    let (address, farm, alice, mut alice_events) =
        relaunch::<B>("network_relaunch_accepting", settings).await;
    assert_eq!(alice.address().await.unwrap(), address);

    let bob = BotSettings::new("Bob");
    let (bob, mut bob_events) = farm.create_bot(bob).await.unwrap();
    bob.initiate_connection(address).await.unwrap();

    tokio::join!(
        next::<ContactConnected, _>(&mut alice_events),
        next::<ContactConnected, _>(&mut bob_events),
    );
    clean_up(&farm, &[alice.user_id(), bob.user_id()]).await;
}

fn alice() -> BotSettings {
    BotSettings::new("Alice")
}

/// An instance whose default user `Alice` has a published address that accepts contacts
async fn instance_with_address<B: Backend>(
    name: &str,
) -> (B::Client, Bot<B::Client>, EventStream<B::Event>) {
    let (client, events) = new_instance::<B>(name, "Alice").await;
    let bot = Bot::init(client.clone(), alice().auto_accept())
        .await
        .unwrap();

    (client, bot, events)
}

async fn profile_link<C: ClientApi<Error: std::fmt::Debug>>(bot: &Bot<C>) -> Option<String> {
    bot.profile().await.unwrap().contact_link
}

async fn accepts_automatically<C: ClientApi<Error: std::fmt::Debug>>(bot: &Bot<C>) -> bool {
    let address = bot.client().show_address(bot.user_id()).await.unwrap();
    address.contact_link.address_settings.auto_accept.is_some()
}

async fn no_launch_deletes_an_address<B: Backend>() {
    let (client, bot, _events) = instance_with_address::<B>("network_kept_address").await;
    let address = bot.address().await.unwrap();

    for is_hidden in [false, true] {
        for settings in [alice(), alice().auto_accept()] {
            if is_hidden {
                bot.hide_address().await.unwrap();
            }

            let bot = Bot::init(client.clone(), settings).await.unwrap();

            assert_eq!(bot.address().await.unwrap(), address);
        }
    }

    bot.delete_address().await.unwrap();
}

async fn a_launch_without_auto_accept_turns_it_off<B: Backend>() {
    let (client, bot, _events) = instance_with_address::<B>("network_not_accepting").await;

    for is_hidden in [false, true] {
        Bot::init(client.clone(), alice().auto_accept())
            .await
            .unwrap();
        if is_hidden {
            bot.hide_address().await.unwrap();
        }

        Bot::init(client.clone(), alice()).await.unwrap();

        assert!(!accepts_automatically(&bot).await);
    }

    bot.delete_address().await.unwrap();
}

async fn a_launch_without_auto_accept_keeps_the_address_published<B: Backend>() {
    let (client, bot, _events) = instance_with_address::<B>("network_kept_link").await;
    let link = profile_link(&bot).await;
    assert!(link.is_some());

    Bot::init(client, alice().with_bio("A new bio"))
        .await
        .unwrap();

    assert_eq!(profile_link(&bot).await, link);
    bot.delete_address().await.unwrap();
}

async fn auto_accept_replaces_the_link_of_an_address_that_is_gone<B: Backend>() {
    let (client, bot, _events) = instance_with_address::<B>("network_old_link").await;
    let old_link = profile_link(&bot).await;
    bot.delete_address().await.unwrap();
    let link = old_link.clone();
    bot.update_profile(move |profile| profile.contact_link = link)
        .await
        .unwrap();
    assert_eq!(profile_link(&bot).await, old_link);

    Bot::init(client, alice().auto_accept()).await.unwrap();

    let new_link = profile_link(&bot).await;
    assert!(new_link.is_some());
    assert_ne!(new_link, old_link);
    bot.delete_address().await.unwrap();
}

async fn a_launch_that_failed_at_any_step_is_completed_by_the_next_one<B: Backend>() {
    let (client, _events) = new_instance::<B>("network_failed_steps", "Default").await;
    let steps = [
        "/_create user ",
        "/_show_address ",
        "/_profile ",
        "/_address ",
        "/_address_settings ",
        "/_profile_address ",
    ];

    for (n, rejected) in steps.into_iter().enumerate() {
        let settings = BotSettings::new(format!("Bot{n}")).auto_accept();
        let client = client.clone();
        let failing = Rejecting {
            client: client.clone(),
            rejected,
        };
        assert!(Bot::init(failing, settings.clone()).await.is_err());

        let bot = Bot::init(client, settings).await.unwrap();

        assert!(accepts_automatically(&bot).await, "{rejected}");
        assert!(profile_link(&bot).await.is_some(), "{rejected}");
        bot.delete_address().await.unwrap();
    }
}

async fn an_address_is_not_published_before_auto_accept_is_on<B: Backend>() {
    let (client, _events) = new_instance::<B>("network_publishing_order", "Alice").await;
    let bot = Bot::init(client.clone(), alice()).await.unwrap();
    let client = Rejecting {
        client,
        rejected: "/_address_settings ",
    };

    assert!(Bot::init(client, alice().auto_accept()).await.is_err());

    assert_eq!(profile_link(&bot).await, None);
    bot.delete_address().await.unwrap();
}

macro_rules! network_tests {
    ($backend:ident, $attributes:tt) => {
        real_test! { $attributes $backend messages_arrive_before_and_after_a_promotion }
        real_test! {
            $attributes $backend
            a_relaunch_without_auto_accept_keeps_the_address_and_accepts_by_hand
        }
        real_test! {
            $attributes $backend a_relaunch_with_auto_accept_keeps_the_address_and_accepts
        }
        real_test! { $attributes $backend no_launch_deletes_an_address }
        real_test! { $attributes $backend a_launch_without_auto_accept_turns_it_off }
        real_test! {
            $attributes $backend a_launch_without_auto_accept_keeps_the_address_published
        }
        real_test! {
            $attributes $backend auto_accept_replaces_the_link_of_an_address_that_is_gone
        }
        real_test! {
            $attributes $backend a_launch_that_failed_at_any_step_is_completed_by_the_next_one
        }
        real_test! { $attributes $backend an_address_is_not_published_before_auto_accept_is_on }
    };
}

#[cfg(feature = "ffi")]
mod ffi {
    use crate::bot::farm::real_tests::backend::Ffi;

    network_tests!(Ffi, [#[ignore = "Uses the public SimpleX servers"]]);
}

#[cfg(feature = "cli")]
mod ws {
    use crate::bot::farm::real_tests::backend::Ws;

    network_tests!(Ws, [#[ignore = "Needs simplex-chat and uses the public SimpleX servers"]]);
}
