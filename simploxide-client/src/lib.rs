#![cfg_attr(docsrs, feature(doc_cfg))]
//! For first-time users, it's recommended to get hands-on experience by running some example bots
//! on [GitHub](https://github.com/a1akris/simploxide/tree/main/simploxide-client) before writing
//! their own.
//!
//! This SDK is intended to be used with the `tokio` runtime. Here are the steps to implement any bot:
//!
//! ### 1. Choose a backend
//!
//! `simploxide` supports both **WebSocket** and **FFI** SimpleX-Chat backends.
//! All FFI-exclusive methods are reimplemented in native Rust, so in practice the backends differ
//! only in their runtime characteristics: a single-process app via **FFI** vs. an app that
//! connects to a running SimpleX-Chat **WebSocket** server.
//!
//! Since both backends are equally capable, always start development with the **WebSocket** backend
//! (enabled by default). Switching to **FFI** later is as simple as replacing `ws` imports with
//! `ffi` imports, but **FFI** requires configuring the crate build and obliges you to use the
//! AGPL-3.0 license. You can read more about switching to **FFI** in the `simploxide-sxcrt-sys` crate docs.
//!
//! ### 2. Initialise the bot
//!
//! `simploxide` provides convenient bot builders to launch and configure your bot.
//!
//! ```ignore
//! let (bot, events, mut cli) = ws::BotBuilder::new("YesMan", 5225)
//!     .db_prefix("db/bot")
//!     // Create a public bot address that auto-accepts new users with a welcome message.
//!     .auto_accept_with(
//!         "Hello, I'm a bot that always agrees with my users",
//!     )
//!     // Launch the CLI, connect the client, and initialise the bot.
//!     .launch()
//!     .await?;
//!
//! let address = bot.address().await?;
//! println!("My address: {address}");
//! ```
//!
//! See all available options in [ws::BotBuilder] and [ffi::BotBuilder].
//!
//! ### 3. Set up an event dispatcher
//!
//! Dispatchers are zero-cost and provide a convenient API for handling events.
//!
//! ```ignore
//! // into_dispatcher accepts any type and creates a dispatcher from the event stream.
//! // The value provided here is passed into all event handlers as a second argument.
//! events.into_dispatcher(bot)
//!     .on(new_messages)
//!     // Optional: without it the first error of a handler stops the dispatcher
//!     .on_error(dispatcher::skip_bad_responses)
//!     .dispatch()
//!     .await
//!     .result?;
//! ```
//!
//! Learn more about dispatchers in the [dispatcher] and [EventStream] docs.
//!
//! ### 4. Implement event handlers
//!
//! The first handler argument determines which event the handler processes. The return type
//! determines how it can stop the dispatcher, see [`HandlerOutput`].
//!
//! ```ignore
//! async fn new_messages(ev: Arc<NewChatItems>, bot: Bot) -> ws::ClientResult {
//!     for (chat, msg, content) in ev.filter_messages() {
//!         bot.update_msg_reaction(chat, msg, Reaction::Set("👍")).await?;
//!
//!         bot.send_msg(chat, "I absolutely agree with this!".bold())
//!            .reply_to(msg)
//!            .await?;
//!     }
//!
//!     Ok(())
//! }
//! ```
//!
//! Message builders are quite powerful, see [`messages`] for details. In most places where an
//! ID is expected you can pass a struct directly; see the type-safe conversions available in [id].
//!
//! ### 5. Execute cleanup before exiting
//!
//! ```ignore
//! bot.shutdown().await;
//! cli.kill().await?;
//! ```
//!
//! ## Features
//!
//! `simploxide` strives to be a minimal library for simple bots while also coming with batteries
//! included for all sorts of the advanced use cases. The balance is maintained through feature
//! gates documented below:
//!
//! - **`cli`** *(default)*: WebSocket backend ([`ws`]) with a built-in runner that spawns and
//!   manages a local `simplex-chat` process. Use [`ws::BotBuilder::launch`] to start everything
//!   in one call.
//!
//! - **`websocket`**: WebSocket backend ([`ws`]) without the CLI runner. Use
//!   [`ws::BotBuilder::connect`] to attach to an already-running `simplex-chat` server.
//!
//! - **`ffi`**: FFI backend ([`ffi`]) that embeds the SimpleX-Chat library in-process.
//!   Requires AGPL-3.0 and additional build configuration; see `simploxide-sxcrt-sys`.
//!
//! - **`native_crypto`**: Native Rust implementation of client-side encryption(XSalsa20 + Poly1305). Enables
//!   [`ImagePreview::from_crypto_file`](preview::ImagePreview::from_crypto_file) and [crypto::fs]
//!   module allowing to encrypt decrypt files directly in the Rust code
//!
//! - **`multimedia`**: Image transcoding via the `image` crate. Enables
//!   [`preview::transcoder::Transcoder`] and automatic thumbnail generation for [`messages::Image`].
//!   [`preview::ImagePreview`] automatically tries to transcode its sources to JPEGs with this
//!   feature on
//!
//! - **`xftp`**: Enables [`xftp::XftpClient`], which streamlines file downloads via
//!   `download_file` method.
//!
//! - **`cancellation`**: Re-exports [`tokio_util::sync::CancellationToken`] and enables helper
//!   methods for cooperative shutdown.
//!
//! - **`crypto`**: Enables `zeroize` and `rand` crates and exposes interfaces allowing end-users
//!   to reimplement SimpleX crypto in a way compatible with `simploxide`. Pulled in automatically by
//!   `native_crypto`. Useful on its own if you wish to use your own crypto implementation.
//!
//! - **`farm`**: Enables bot farms that manage multiple bots on the same SimpleX instance.
//!
//! - **`fullcli`**: Convenience bundle: `cli` + `native_crypto` + `multimedia` + `xftp` +
//!   `cancellation` + `farm`.
//!
//! - **`fullffi`**: Convenience bundle: `ffi` + `native_crypto` + `multimedia` + `xftp` +
//!   `cancellation` + `farm`.
//!
//! ### How to work with this documentation?
//!
//! The [bot] page should be your primary reference and the [events] page your secondary one.
//! From these two pages you should be able to find everything in a structured manner.

#[cfg(feature = "crypto")]
pub mod crypto;
#[cfg(feature = "ffi")]
pub mod ffi;
#[cfg(feature = "websocket")]
pub mod ws;
#[cfg(feature = "xftp")]
pub mod xftp;

pub mod bot;
pub mod command_dispatch;
pub mod dispatcher;
pub mod est_size;
pub mod ext;
pub mod id;
pub mod messages;
pub mod prelude;
pub mod preview;
pub mod remote;

mod util;

pub use simploxide_api_types::{
    self as types,
    client_api::{self, BadResponseError, ClientApi, ClientApiError},
    commands, events,
    events::{Event, EventKind},
    responses,
    utils::CommandSyntax,
};

#[cfg(feature = "cancellation")]
pub use tokio_util::{self, sync::CancellationToken};

pub use dispatcher::{DispatchChain, HandlerOutput, OrBreak, SkipBadResponse, Stopped};

use futures::{Stream, TryStreamExt as _};

use std::{
    ops::ControlFlow,
    pin::Pin,
    sync::Arc,
    task::{Context, Poll},
};

use crate::id::UserId;

/// The high level event stream that embeds event filtering.
///
/// Parsing SimpleX events may be costly, they are quite large deeply nested structs with a lot of
/// [`String`] and [`std::collections::BTreeMap`] types. This stream provides filtering APIs
/// allowing to parse and propagate events the application handles and drop all other events early
/// without allocating any extra memory.
///
/// By default filters are disabled and no events are dropped. Use [`Self::set_filter`] to only
/// receive events you're interested in.
///
/// Use [`Self::into_dispatcher`] to handle events conveniently. Dispatchers are completely
/// zerocost, manage filters internally, and provide a high-level easy to use API covering the
/// absolute majority of use cases.
pub struct EventStream<P> {
    user_filter: Option<UserFilter>,
    kind_filter: [bool; EventKind::COUNT],
    receiver: tokio::sync::mpsc::UnboundedReceiver<P>,
    hooks: Vec<Arc<dyn Hook>>,
}

impl<P> FromIterator<P> for EventStream<P> {
    fn from_iter<I: IntoIterator<Item = P>>(iter: I) -> Self {
        let (sender, receiver) = tokio::sync::mpsc::unbounded_channel();

        for item in iter {
            sender.send(item).unwrap();
        }

        Self::from(receiver)
    }
}

impl<P> From<tokio::sync::mpsc::UnboundedReceiver<P>> for EventStream<P> {
    fn from(receiver: tokio::sync::mpsc::UnboundedReceiver<P>) -> Self {
        Self {
            user_filter: None,
            kind_filter: [true; EventKind::COUNT],
            receiver,
            hooks: Vec::new(),
        }
    }
}

impl<P> EventStream<P> {
    pub fn into_receiver(self) -> tokio::sync::mpsc::UnboundedReceiver<P> {
        self.receiver
    }

    /// Allows to unconditionally intercept events as specified by the [`Hook`] trait
    pub fn add_hook(&mut self, hook: Arc<dyn Hook>) -> &mut Self {
        self.hooks.push(hook);
        self
    }

    #[cfg(feature = "xftp")]
    pub fn hook_xftp<C: 'static + Clone + Send + ClientApi>(
        mut self,
        client: C,
    ) -> (xftp::XftpClient<C>, Self) {
        let downloads = Arc::<xftp::XftpManager>::default();
        let xftp_client = xftp::XftpClient::new(client, Arc::clone(&downloads));

        self.add_hook(Arc::new(xftp::XftpHook::new(downloads)));

        (xftp_client, self)
    }

    /// Setting this hook enables support for remote control sessions
    ///
    /// See [`remote::CtrlHandle`]
    pub fn hook_remote_control(mut self) -> (Arc<remote::CtrlHandle>, Self) {
        let handle = Arc::new(remote::CtrlHandle::new());
        self.add_hook(Arc::new(remote::CtrlHook::new(handle.clone())));

        (handle, self)
    }

    /// Set stream owner. Events with different UserIds will be filtered out
    pub fn set_owner(&mut self, id: id::UserId) -> &mut Self {
        self.user_filter = Some(UserFilter::Include(id));
        self
    }

    /// Events for the specified user ID will be filtered out.
    ///
    /// Currently, only a single user ID can be excluded, calling this method multiple times
    /// overwrites the excluded user ID.
    pub fn exclude_user(&mut self, id: id::UserId) -> &mut Self {
        self.user_filter = Some(UserFilter::Exclude(id));
        self
    }

    /// Remove stream/owner or user exclusion
    pub fn unset_user(&mut self) -> &mut Self {
        self.user_filter = None;
        self
    }

    pub fn set_filter<I: IntoIterator<Item = EventKind>>(&mut self, f: Filter<I>) -> &mut Self {
        match f {
            Filter::Accept(kinds) => {
                self.reject_all();
                for kind in kinds {
                    self.kind_filter[kind.as_usize()] = true;
                }
            }
            Filter::AcceptAllExcept(kinds) => {
                self.accept_all();
                for kind in kinds {
                    self.kind_filter[kind.as_usize()] = false;
                }
            }
            Filter::AcceptAll => self.accept_all(),
        }

        self
    }

    pub fn accept(&mut self, kind: EventKind) {
        self.kind_filter[kind.as_usize()] = true;
    }

    pub fn reject(&mut self, kind: EventKind) {
        self.kind_filter[kind.as_usize()] = false;
    }

    pub fn accept_all(&mut self) {
        self.set_all(true);
    }

    pub fn reject_all(&mut self) {
        self.set_all(false)
    }

    /// After this call stream stops receiving new events. You still need to consume all buffered events for graceful cleanup.
    ///
    /// Use [Self::discard] if you want to drop all events gracefully
    pub fn close(&mut self) {
        self.receiver.close();
    }

    /// Discards the stream and executes a proper cleanup
    pub async fn discard(mut self) {
        self.close();
        self.reject_all();

        while self.receiver.recv().await.is_some() {}
    }

    fn set_all(&mut self, new: bool) {
        self.kind_filter.fill(new);
    }

    fn matches_user_filter(&self, owner: Option<id::UserId>) -> bool {
        match (self.user_filter, owner) {
            (Some(UserFilter::Include(user)), Some(owner)) => user == owner,
            (Some(UserFilter::Exclude(user)), Some(owner)) => user != owner,
            _ => true,
        }
    }
}

impl<P: EventParser> EventStream<P> {
    /// Turns stream into a [`DispatchChain`] builder with the provided `ctx`. The `ctx` is an
    /// arbitrary type that can be used within event handlers. Use [`dispatcher::Dispatcher::seq`] to add
    /// sequential handlers: `AsyncFnMut(Arc<Ev>, &mut Ctx)`; or [`dispatcher::Dispatcher::on`] for concurrent
    /// ones: `AsyncFn(Arc<Ev>, Ctx) where Ctx: 'static + Clone + Send`.
    pub fn into_dispatcher<C>(self, ctx: C) -> DispatchChain<P, C> {
        DispatchChain::with_ctx(self, ctx)
    }

    /// Waits for a particular event `Ev` **dropping** other events in the process. This method is
    /// mostly useful in bot initialisation scenarios when the bot doesn't have any active users.
    /// Misusing this method may result in not receiving user messages and other important events.
    pub async fn wait_for<Ev: events::EventData>(&mut self) -> Result<Option<Arc<Ev>>, P::Error> {
        self.reject_all();
        self.accept(Ev::KIND);
        let result = self.try_next().await;
        self.accept_all();

        let ev = result?;
        Ok(ev.map(|ev| Ev::from_event(ev).unwrap()))
    }

    /// Waits for one one of the events in the `kinds` list **dropping** other events in the
    /// process. Returns the first encountered event of the specified kind. This method is mostly
    /// useful in bot initialisation scenarios when the bot doesn't have any active users. Misusing
    /// this method may result in not receiving user messages and other important events.
    pub async fn wait_for_any(
        &mut self,
        kinds: impl IntoIterator<Item = EventKind>,
    ) -> Result<Option<Event>, P::Error> {
        self.set_filter(Filter::Accept(kinds));
        let result = self.try_next().await;
        self.accept_all();
        result
    }

    /// Call `f` on each event until it stops, or the stream ends or fails. See
    /// [`HandlerOutput`] for what `f` may return: each of its errors stops the streaming.
    pub async fn stream_events<O, F>(mut self, mut f: F) -> Stopped<P, (), O::Value, O::Error>
    where
        O: HandlerOutput,
        O::Error: From<P::Error>,
        F: AsyncFnMut(Event) -> O,
    {
        let result = loop {
            let event = match self.try_next().await {
                Ok(Some(event)) => event,
                Ok(None) => break Ok(None),
                Err(e) => break Err(e.into()),
            };

            match f(event).await.into_step() {
                Ok(ControlFlow::Continue(())) => (),
                Ok(ControlFlow::Break(result)) => break result.map(Some),
                Err(e) => break Err(e),
            }
        };

        self.stopped((), result)
    }

    /// Like [`Self::stream_events`], with exclusive access to `ctx`
    pub async fn stream_events_with_ctx_mut<O, Ctx, F>(
        mut self,
        mut f: F,
        mut ctx: Ctx,
    ) -> Stopped<P, Ctx, O::Value, O::Error>
    where
        O: HandlerOutput,
        O::Error: From<P::Error>,
        F: AsyncFnMut(Event, &mut Ctx) -> O,
    {
        let result = loop {
            let event = match self.try_next().await {
                Ok(Some(event)) => event,
                Ok(None) => break Ok(None),
                Err(e) => break Err(e.into()),
            };

            match f(event, &mut ctx).await.into_step() {
                Ok(ControlFlow::Continue(())) => (),
                Ok(ControlFlow::Break(result)) => break result.map(Some),
                Err(e) => break Err(e),
            }
        };

        self.stopped(ctx, result)
    }

    /// Like [`Self::stream_events`], with a clone of `ctx` for each event
    pub async fn stream_events_with_ctx_cloned<O, Ctx, F>(
        mut self,
        f: F,
        ctx: Ctx,
    ) -> Stopped<P, Ctx, O::Value, O::Error>
    where
        Ctx: Clone,
        O: HandlerOutput,
        O::Error: From<P::Error>,
        F: AsyncFn(Event, Ctx) -> O,
    {
        let result = loop {
            let event = match self.try_next().await {
                Ok(Some(event)) => event,
                Ok(None) => break Ok(None),
                Err(e) => break Err(e.into()),
            };

            match f(event, ctx.clone()).await.into_step() {
                Ok(ControlFlow::Continue(())) => (),
                Ok(ControlFlow::Break(result)) => break result.map(Some),
                Err(e) => break Err(e),
            }
        };

        self.stopped(ctx, result)
    }

    fn stopped<Ctx, T, E>(self, ctx: Ctx, result: Result<Option<T>, E>) -> Stopped<P, Ctx, T, E> {
        Stopped {
            events: self,
            ctx,
            unprocessed: Vec::new(),
            result,
        }
    }
}

pub enum Filter<I: IntoIterator<Item = EventKind>> {
    Accept(I),
    AcceptAll,
    AcceptAllExcept(I),
}

impl<P: EventParser> Stream for EventStream<P> {
    type Item = Result<Event, P::Error>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        loop {
            match self.receiver.poll_recv(cx) {
                Poll::Ready(Some(raw_event)) => {
                    match raw_event.parse_user_id() {
                        Ok(owner) => {
                            if !self.matches_user_filter(owner) {
                                continue;
                            }
                        }
                        Err(e) => break Poll::Ready(Some(Err(e))),
                    };

                    let kind = match raw_event.parse_kind() {
                        Ok(kind) => kind,
                        Err(e) => break Poll::Ready(Some(Err(e))),
                    };

                    if !self.hooks.iter().any(|h| h.should_intercept(kind))
                        && !self.kind_filter[kind.as_usize()]
                    {
                        continue;
                    }

                    match raw_event.parse_event() {
                        Ok(event) => {
                            for hook in self.hooks.iter_mut() {
                                if hook.should_intercept(kind) {
                                    hook.intercept_event(event.clone());
                                }
                            }

                            if self.kind_filter[kind.as_usize()] {
                                break Poll::Ready(Some(Ok(event)));
                            }
                        }
                        Err(e) => break Poll::Ready(Some(Err(e))),
                    }
                }
                Poll::Ready(None) => {
                    for hook in &self.hooks {
                        hook.on_end();
                    }

                    break Poll::Ready(None);
                }
                Poll::Pending => break Poll::Pending,
            }
        }
    }
}

/// A helper trait meant to be implemented by raw event types
pub trait EventParser {
    type Error;

    /// Parse kind cheaply without allocations
    fn parse_kind(&self) -> Result<EventKind, Self::Error>;

    /// Parse user ID cheaply without allocations
    fn parse_user_id(&self) -> Result<Option<id::UserId>, Self::Error>;

    /// Parse the whole events
    fn parse_event(&self) -> Result<Event, Self::Error>;
}

impl EventParser for Event {
    type Error = std::convert::Infallible;

    fn parse_kind(&self) -> Result<EventKind, Self::Error> {
        Ok(self.kind())
    }

    fn parse_user_id(&self) -> Result<Option<id::UserId>, Self::Error> {
        // SAFETY: In fully parsed event the ID cannot be zero.
        Ok(self
            .user_id()
            .map(|id| unsafe { UserId::from_raw_unchecked(id) }))
    }

    fn parse_event(&self) -> Result<Event, Self::Error> {
        // Cheap Arc Clone
        Ok(self.clone())
    }
}

pub trait Hook: 'static + Send + Sync {
    /// Return true if you want to intercept the given event kind. [`Self::intercept_event`] won't
    /// be called kinds this method returned false
    fn should_intercept(&self, kind: EventKind) -> bool;

    /// Hooks must not block the event stream; this method should be a cheap synchronous call.
    /// Delegate heavy work to another thread or spawn async tasks internally.
    fn intercept_event(&self, event: Event);

    /// Called when the stream has ended, so that no more events will be intercepted. It may be
    /// called more than once. A stream also drops its hooks when it is dropped
    fn on_end(&self) {}
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum UserFilter {
    Include(id::UserId),
    Exclude(id::UserId),
}

/// Syntactic sugar for constructing [`Preferences`](simploxide_api_types::Preferences) values.
///
/// ```ignore
/// Preferences {
///     timed_messages: preferences::timed_messages::yes(Duration::from_hours(4)),
///     full_delete: preferences::YES,
///     reactions: preferences::ALWAYS,
///     voice: preferences::NO,
///     files: preferences::ALWAYS,
///     calls: preferences::YES,
///     sessions: preferences::NO,
///     commands: None,
///     undocumented: Default::default(),
/// }
/// ```
pub mod preferences {
    use simploxide_api_types::{FeatureAllowed, SimplePreference};

    pub const ALWAYS: Option<SimplePreference> = Some(SimplePreference {
        allow: FeatureAllowed::Always,
        undocumented: serde_json::Value::Null,
    });

    pub const YES: Option<SimplePreference> = Some(SimplePreference {
        allow: FeatureAllowed::Yes,
        undocumented: serde_json::Value::Null,
    });

    pub const NO: Option<SimplePreference> = Some(SimplePreference {
        allow: FeatureAllowed::No,
        undocumented: serde_json::Value::Null,
    });

    pub mod timed_messages {
        use super::*;
        use simploxide_api_types::TimedMessagesPreference;

        pub const TTL_MAX: std::time::Duration = std::time::Duration::from_hours(8784);

        pub fn ttl_to_secs(ttl: std::time::Duration) -> i32 {
            let clamped = std::cmp::min(ttl, TTL_MAX);
            clamped.as_secs() as i32
        }

        pub fn always(ttl: std::time::Duration) -> Option<TimedMessagesPreference> {
            Some(TimedMessagesPreference {
                allow: FeatureAllowed::Always,
                ttl: Some(ttl_to_secs(ttl)),
                undocumented: serde_json::Value::Null,
            })
        }

        pub fn yes(ttl: std::time::Duration) -> Option<TimedMessagesPreference> {
            Some(TimedMessagesPreference {
                allow: FeatureAllowed::Yes,
                ttl: Some(ttl_to_secs(ttl)),
                undocumented: serde_json::Value::Null,
            })
        }

        pub const NO: Option<TimedMessagesPreference> = Some(TimedMessagesPreference {
            allow: FeatureAllowed::No,
            ttl: None,
            undocumented: serde_json::Value::Null,
        });
    }

    pub mod group {
        use simploxide_api_types::{GroupFeatureEnabled, GroupPreference};

        pub const YES: Option<GroupPreference> = Some(GroupPreference {
            enable: GroupFeatureEnabled::On,
            undocumented: serde_json::Value::Null,
        });

        pub const NO: Option<GroupPreference> = Some(GroupPreference {
            enable: GroupFeatureEnabled::Off,
            undocumented: serde_json::Value::Null,
        });

        pub mod timed_messages {
            use crate::preferences::timed_messages::ttl_to_secs;
            use simploxide_api_types::{GroupFeatureEnabled, TimedMessagesGroupPreference};

            pub fn yes(ttl: std::time::Duration) -> Option<TimedMessagesGroupPreference> {
                Some(TimedMessagesGroupPreference {
                    enable: GroupFeatureEnabled::On,
                    ttl: Some(ttl_to_secs(ttl)),
                    undocumented: serde_json::Value::Null,
                })
            }

            pub const NO: Option<TimedMessagesGroupPreference> =
                Some(TimedMessagesGroupPreference {
                    enable: GroupFeatureEnabled::Off,
                    ttl: None,
                    undocumented: serde_json::Value::Null,
                });
        }

        pub mod role {
            use simploxide_api_types::{GroupFeatureEnabled, GroupMemberRole, RoleGroupPreference};

            pub const fn yes(role: GroupMemberRole) -> Option<RoleGroupPreference> {
                Some(RoleGroupPreference {
                    enable: GroupFeatureEnabled::On,
                    role: Some(role),
                    undocumented: serde_json::Value::Null,
                })
            }

            /// **WARN:** This const was not tested and may be invalid
            pub const NO: Option<RoleGroupPreference> = Some(RoleGroupPreference {
                enable: GroupFeatureEnabled::Off,
                role: None,
                undocumented: serde_json::Value::Null,
            });
        }

        pub mod support {
            use simploxide_api_types::{GroupFeatureEnabled, SupportGroupPreference};

            pub const YES: Option<SupportGroupPreference> = Some(SupportGroupPreference {
                enable: GroupFeatureEnabled::On,
                undocumented: serde_json::Value::Null,
            });

            pub const NO: Option<SupportGroupPreference> = Some(SupportGroupPreference {
                enable: GroupFeatureEnabled::Off,
                undocumented: serde_json::Value::Null,
            });
        }
    }
}
