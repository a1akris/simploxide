//! Bot farm managing multiple bots on the same SimpleX instance
//!
//! # Bots and ghosts
//!
//! A bot has an event stream of its own. A ghost doesn't: its events go to the general stream. Users
//! that are older than a farm instance are ghosts unless they're prepared as bots. A running farm
//! can promote a ghost to a bot, but not the other way round.
//!
//! # Cancellation
//!
//! A running farm creates and deletes users in tasks of their own. Dropping the future of such a
//! call, for example on a timeout, doesn't stop it: the call continues in the background. A bot that
//! it was about to return isn't started then: a ghost stays a ghost, and a prepared bot keeps its
//! stream. A user created this way is a ghost.
//!
//! Such calls run one at a time, in the order they were made. So a cancelled call takes effect
//! before the calls that were made after it.
//!
//! # Command order
//!
//! Commands sent through handles of one bot run in the order in which they were sent. There is no
//! order between different bots.
//!
//! The farm switches the active user of SimpleX between the bots, so it has to know when a command
//! changes it. Use the typed [`ClientApi`] methods for that. Raw commands such as `/user` are not
//! supported on farm bots.

use futures::FutureExt as _;
use serde::Deserialize;
use simploxide_api_types::{
    NewUser, User, UserInfo,
    client_api::{BadResponseError, ClientApi},
    commands::{ApiDeleteUser, ApiSetActiveUser},
    errors::{ChatError, ChatErrorType},
};
use tokio::sync::{
    Mutex,
    mpsc::{self, UnboundedReceiver, UnboundedSender},
    oneshot,
};

use std::{collections::HashMap, marker::PhantomData, sync::Arc};

use crate::{
    EventParser, EventStream,
    bot::{BotName, BotSettings},
    ext::ClientApiExt as _,
    id::UserId,
};

mod demux;
#[cfg(test)]
mod model_tests;
mod mux;
#[cfg(all(test, any(feature = "ffi", feature = "cli")))]
mod real_tests;

use demux::{BotMap, Channel};

use super::{Bot, corrected_name};

/// The handle of a bot
#[cfg(feature = "xftp")]
pub type FarmBot<C> = Bot<crate::xftp::XftpClient<DelegateClient<C, BotRole>>>;

/// The handle of a bot
#[cfg(not(feature = "xftp"))]
pub type FarmBot<C> = Bot<DelegateClient<C, BotRole>>;

/// The handle of a ghost. It has the methods of a [`FarmBot`], but is a type of its own
#[cfg(feature = "xftp")]
pub type FarmGhost<C> = Bot<crate::xftp::XftpClient<DelegateClient<C, GhostRole>>>;

/// The handle of a ghost. It has the methods of a [`FarmBot`], but is a type of its own
#[cfg(not(feature = "xftp"))]
pub type FarmGhost<C> = Bot<DelegateClient<C, GhostRole>>;

/// Marks the [`DelegateClient`] of a [`FarmBot`]
#[derive(Debug, Clone, Copy)]
pub struct BotRole;

/// Marks the [`DelegateClient`] of a [`FarmGhost`]
#[derive(Debug, Clone, Copy)]
pub struct GhostRole;

/// The user id of a bot. Ghosts don't have one, so their ids can't be passed where a bot is expected
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BotId(UserId);

impl From<BotId> for UserId {
    fn from(bot_id: BotId) -> Self {
        bot_id.0
    }
}

impl std::fmt::Display for BotId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

/// A user of a running farm, see [`BotFarm::find`]
pub enum FarmUser<C: ClientApi> {
    Bot(BotId),
    Ghost(FarmGhost<C>),
}

pub type InitFarm<C, P> = BotFarm<Init<C, P>>;

pub type RunningFarm<C, P> = BotFarm<Running<C, P>>;

#[derive(Clone)]
pub struct BotFarm<S> {
    state: S,
}

impl<C: ClientApi, P: EventParser> BotFarm<Init<C, P>> {
    /// The `farm_name` is the name of the special bot managing the bot farm, it cannot be accessed
    /// directly. It is mostly used as an intermediary user deleting other users under the hood.
    /// It can't be deleted, neither by the farm nor through a bot.
    pub async fn init(
        farm_name: impl Into<String>,
        client: C,
        events: EventStream<P>,
    ) -> Result<Self, C::Error> {
        let mut farm_name = farm_name.into();
        let resp = client.users().await?;
        let find = |name: &str| {
            resp.iter()
                .find(|info| info.user.profile.display_name == name)
                .map(UserId::from)
        };
        let mut is_new = false;

        let farm_id = match find(&farm_name) {
            Some(user_id) => user_id,
            None => {
                let farm_user = NewUser {
                    profile: Some(Bot::<C>::default_profile(farm_name.clone())),
                    client_service: false,
                    past_timestamp: false,
                    user_chat_relay: false,
                    undocumented: Default::default(),
                };

                match client.new_user(farm_user).await {
                    Ok(response) => {
                        is_new = true;
                        farm_name = response.user.profile.display_name.clone();
                        UserId::from(&response.user)
                    }
                    Err(error) => {
                        let Some(valid_name) = corrected_name(&error, &farm_name) else {
                            return Err(error);
                        };

                        farm_name = valid_name;
                        find(&farm_name).ok_or(error)?
                    }
                }
            }
        };

        let bots = demux::FxDashMap::with_hasher(rustc_hash::FxBuildHasher);
        let mut cache = Cache::default();
        cache.load(&resp, farm_id, &bots);

        // Creating the farm user made it the active one
        if is_new {
            cache.deactivate_all();
        }

        let state = Init {
            client,
            events,
            farm_id,
            farm_name,
            bots,
            cache,
        };

        Ok(Self { state })
    }

    /// Total users count on the farm excluding the farm user.
    ///
    /// After a cancelled call that changes users, this and the other accessors are updated by the
    /// next such call.
    pub fn users_count(&self) -> usize {
        self.state.cache.len()
    }

    /// Iterate over all users excluding the farm user
    pub fn users(&self) -> impl Iterator<Item = &User> {
        self.state.cache.values()
    }

    pub fn user(&self, name: &str) -> Option<&User> {
        self.state.cache.get(name)
    }

    /// Permanently delete a user.
    ///
    /// The farm user can't be deleted, this fails with the `CantDeleteActiveUser` chat error.
    pub async fn remove(&mut self, user_id: impl Into<UserId>) -> Result<(), C::Error> {
        let user_id = user_id.into();

        if user_id == self.state.farm_id {
            return Err(farm_user_deletion(user_id).into());
        }

        self.refresh_cache().await?;
        self.state.cache.is_stale = true;

        match self.delete_user(user_id).await {
            Ok(()) => {
                self.state.cache.is_stale = false;
                Ok(())
            }
            Err(error) => {
                // The user may be gone nevertheless
                if let Err(err) = self.reload_cache().await {
                    log::warn!("Failed to reload the users of the farm: {err}");
                }

                Err(error)
            }
        }
    }

    pub async fn remove_by_name(&mut self, name: &str) -> Result<(), C::Error> {
        self.refresh_cache().await?;

        let Some(user) = self.state.cache.get(name) else {
            return Ok(());
        };

        self.remove(UserId::from(user)).await
    }

    async fn delete_user(&mut self, user_id: UserId) -> Result<(), C::Error> {
        self.state
            .client
            .api_set_active_user(ApiSetActiveUser::new(self.state.farm_id.raw()))
            .await?;

        self.state.cache.deactivate_all();

        self.state
            .client
            .api_delete_user(ApiDeleteUser {
                user_id: user_id.raw(),
                del_smp_queues: true,
                view_pwd: None,
            })
            .await?;

        self.state.bots.remove(&user_id);
        self.state
            .cache
            .retain(|_, user| user.user_id != user_id.raw());

        Ok(())
    }

    /// Reload the cache if a call that changed the users didn't finish
    async fn refresh_cache(&mut self) -> Result<(), C::Error> {
        if self.state.cache.is_stale {
            self.reload_cache().await?;
        }

        Ok(())
    }

    /// Prepare a user with its own event stream. Use `take_bot` to extract the bot then.
    ///
    /// See [what a launch changes](BotSettings#what-a-launch-changes).
    pub async fn prepare_bot(
        &mut self,
        settings: BotSettings,
    ) -> Result<BotId, CreateError<C::Error>>
    where
        C: Clone,
    {
        let user_id = self.prepare_inner(settings).await?;
        self.state.bots.insert(user_id, Channel::new_bot());

        Ok(BotId(user_id))
    }

    /// Prepare a ghost user. Ghosts don't have their own event streams, all their events end up in
    /// the general bot farm stream.
    pub async fn prepare_ghost(
        &mut self,
        settings: BotSettings,
    ) -> Result<UserId, CreateError<C::Error>>
    where
        C: Clone,
    {
        let user_id = self.prepare_inner(settings).await?;
        self.state.bots.insert(user_id, Channel::Ghost);

        Ok(user_id)
    }

    /// Transition the farm to the running state by starting dispatching and routing events.
    ///
    /// Returns a running farm and a general [`EventStream`] that receives:
    /// - events belonging to ghost users
    /// - general events not addressed to a specific user(events without [`User`] struct)
    ///
    /// Farm user events are filtered out
    ///
    /// Handle events or [discard](EventStream::discard) the returned event stream to avoid memory leaks.
    ///
    /// With the `xftp` feature, file downloads of ghosts complete only while this stream is being
    /// polled. Don't discard it if your ghosts download files.
    ///
    /// A user that wasn't prepared is a ghost: its events go to this stream until it is promoted,
    /// for example by [`get_or_create_bot`](BotFarm::get_or_create_bot). If the stream is discarded,
    /// messages received before that are lost. Use [`prepare_bot`](Self::prepare_bot) for the bots
    /// that are known at startup.
    pub fn run(self) -> (BotFarm<Running<C, P>>, EventStream<P>)
    where
        C: 'static + Send,
        C::Error: Send,
        P: 'static + Send,
    {
        let (delegate_client, rx) = DelegateClient::new(self.state.farm_id);
        let farm_user = mux::ProtectedUser::new(self.state.farm_id, self.state.farm_name.clone());
        mux::start(self.state.client, rx, farm_user);

        let bots = Arc::new(self.state.bots);
        let (router, mut unmuxed_events) = demux::start(bots.clone(), self.state.events);

        unmuxed_events.exclude_user(self.state.farm_id);

        #[cfg(feature = "xftp")]
        let (xftp_client, unmuxed_events) = unmuxed_events.hook_xftp(delegate_client.clone());

        let state = Running {
            farm_name: self.state.farm_name,
            client: delegate_client,
            router,
            bots,
            creation: Arc::default(),
            profile_locks: Arc::default(),
            #[cfg(feature = "xftp")]
            xftp: xftp_client.manager(),
        };

        (BotFarm { state }, unmuxed_events)
    }

    async fn prepare_inner(
        &mut self,
        settings: BotSettings,
    ) -> Result<UserId, CreateError<C::Error>>
    where
        C: Clone,
    {
        self.refresh_cache().await?;
        self.state.cache.is_stale = true;

        match self.prepare_user(settings).await {
            Ok(user_id) => {
                self.state.cache.is_stale = false;
                Ok(user_id)
            }
            Err(error) => {
                // A part of the setup may have been done, like a rename
                if let Err(err) = self.reload_cache().await {
                    log::warn!("Failed to reload the users of the farm: {err}");
                }

                Err(error)
            }
        }
    }

    async fn prepare_user(
        &mut self,
        mut settings: BotSettings,
    ) -> Result<UserId, CreateError<C::Error>>
    where
        C: Clone,
    {
        let (user, is_new) = loop {
            if settings.display_name.matches(&self.state.farm_name) {
                return Err(CreateError::FarmUser);
            }

            if let Some(user) = self.state.cache.find(&settings.display_name) {
                break (user.clone(), false);
            }

            if let Some(user) = Bot::create_user(&self.state.client, &mut settings).await? {
                break (user, true);
            }
        };

        let user_id = UserId::from(&user);

        if let Err(error) = self.set_up(user, settings).await {
            if is_new && let Err(err) = self.delete_user(user_id).await {
                log::warn!("Failed to delete incorrectly initialized bot: {err}");
            }

            return Err(error.into());
        }

        Ok(user_id)
    }

    /// Apply the `settings` to an existing user and cache the result
    async fn set_up(&mut self, user: User, settings: BotSettings) -> Result<(), C::Error>
    where
        C: Clone,
    {
        self.state.cache.deactivate_all();
        self.state
            .client
            .api_set_active_user(ApiSetActiveUser::new(user.user_id))
            .await?;

        let bot = Bot::new(
            self.state.client.clone(),
            UserId::from(&user),
            Arc::default(),
        );
        bot.apply(settings, user.profile.contact_link).await?;
        let update = bot.info().await?;

        // The name may have changed
        self.state
            .cache
            .retain(|_, cached| cached.user_id != user.user_id);
        self.state.cache.insert(
            update.user.profile.display_name.clone(),
            update.user.clone(),
        );

        Ok(())
    }

    async fn reload_cache(&mut self) -> Result<(), C::Error> {
        let users = self.state.client.users().await?;
        self.state
            .cache
            .load(&users, self.state.farm_id, &self.state.bots);

        Ok(())
    }
}

impl<C: 'static + ClientApi, P: 'static + Send + EventParser> BotFarm<Running<C, P>>
where
    C::Error: Send,
{
    /// Run an operation under the creation lock, in a task of its own, so it makes progress while the
    /// caller's future isn't polled
    async fn exclusively<T, F, Fut>(&self, operation: F) -> T
    where
        T: 'static + Send,
        F: 'static + Send + FnOnce(Self) -> Fut,
        Fut: 'static + Send + Future<Output = T>,
    {
        // Calls have to run in the order they were made, or a later one could overtake a cancelled
        // one. So each joins the lock queue with its first poll, before its task starts. The queue is
        // only joined by a poll that the cooperative budget doesn't cut short
        let mut queued = Box::pin(tokio::task::unconstrained(
            self.state.creation.clone().lock_owned(),
        ));
        let acquired = (&mut queued).now_or_never();

        let farm = self.clone();
        let task = tokio::spawn(async move {
            let _creation = match acquired {
                Some(guard) => guard,
                None => queued.await,
            };
            operation(farm).await
        });

        match task.await {
            Ok(result) => result,
            Err(e) => match e.try_into_panic() {
                Ok(panic) => std::panic::resume_unwind(panic),
                // Nothing aborts the task, so only a runtime that shuts down can cancel it
                Err(_) => panic!("The tokio runtime shut down during a bot farm operation"),
            },
        }
    }

    /// Return a ghost handle for every user whose events may have reached the general stream since
    /// [`run`](crate::bot::BotFarm::run). Handle an event where it arrives: use this for the events
    /// of the general stream.
    ///
    /// | User | Result |
    /// |------|--------|
    /// | A ghost: prepared, created at runtime, or older than this farm instance | Handle |
    /// | A ghost that is being promoted, or was promoted to a bot | Handle |
    /// | A bot from [`prepare_bot`](BotFarm::prepare_bot), or one whose user [`create_bot`](Self::create_bot) newly created | `None` |
    /// | Deleted or unknown user, farm user | `None` |
    ///
    /// So `is_some()` doesn't mean that the user is a ghost now, use [`find`](Self::find) for that.
    /// A user that was created through a bot's handle is unknown until `find` or a create method
    /// has seen it.
    ///
    /// Each call produces a new independent [`FarmGhost`] handle. Multiple handles for the same
    /// ghost share the underlying command channel and with the `xftp` feature enabled the same
    /// download table, so concurrent `download_file` calls on different handles will work
    /// correctly.
    ///
    /// Downloads of ghosts complete only while the general stream returned by
    /// [`run`](crate::bot::BotFarm::run) is being polled, or, after a [promotion](Self::promote),
    /// the stream of the bot.
    pub fn ghost(&self, user_id: impl Into<UserId>) -> Option<FarmGhost<C>> {
        let user_id = user_id.into();
        let was_ghost = self.state.bots.get(&user_id)?.was_ghost();

        was_ghost.then(|| self.make_ghost(user_id))
    }

    /// The user with exactly this display name. `None` if there is none, or for the farm user.
    ///
    /// With it you can choose between [promoting](Self::promote) a ghost and leaving it as it is.
    pub async fn find(&self, name: &str) -> Result<Option<FarmUser<C>>, C::Error> {
        let name = name.to_owned();
        let found = self
            .exclusively(move |farm: Self| async move { farm.find_locked(&name).await })
            .await?;

        Ok(found.map(|(user_id, is_bot)| {
            if is_bot {
                FarmUser::Bot(BotId(user_id))
            } else {
                FarmUser::Ghost(self.make_ghost(user_id))
            }
        }))
    }

    /// Returns the id of the user and whether it is a bot
    async fn find_locked(&self, name: &str) -> Result<Option<(UserId, bool)>, C::Error> {
        if name == self.state.farm_name {
            return Ok(None);
        }

        let users = self.state.client.users().await?;
        let found = users
            .iter()
            .find(|info| info.user.profile.display_name == name)
            .map(UserId::from);

        Ok(found.map(|user_id| {
            // A user without a route, such as one created through a bot's handle, is a ghost too
            let is_bot = self.state.router.set_ghost::<C::Error>(user_id).is_err();
            (user_id, is_bot)
        }))
    }

    /// Turn a ghost into a bot and return its handle and event stream. Returns `None` if the user was
    /// deleted through the farm, or is a bot already.
    ///
    /// Only the routing of events changes, the profile stays as it is. Events received before the
    /// promotion went to the general stream and may still wait there. Handle them there with
    /// [`ghost`](Self::ghost). Their handler can run at the same time as the bot's, so a bot that
    /// needs strict order should be prepared before [`run`](crate::bot::BotFarm::run).
    ///
    /// Other handles of the ghost stay usable: they send commands as the same user. They get no
    /// event stream.
    ///
    /// ```
    /// # use simploxide_client::{EventParser, bot::farm::{FarmGhost, RunningFarm}, client_api::ClientApi};
    /// async fn promote<C, P>(farm: &RunningFarm<C, P>, ghost: FarmGhost<C>)
    /// where
    ///     C: 'static + ClientApi,
    ///     C::Error: 'static + Send,
    ///     P: 'static + Send + EventParser,
    /// {
    ///     farm.promote(ghost).await;
    /// }
    /// ```
    ///
    /// A bot can't be promoted:
    ///
    /// ```compile_fail,E0308
    /// # use simploxide_client::{EventParser, bot::farm::{FarmBot, RunningFarm}, client_api::ClientApi};
    /// async fn promote<C, P>(farm: &RunningFarm<C, P>, bot: FarmBot<C>)
    /// where
    ///     C: 'static + ClientApi,
    ///     C::Error: 'static + Send,
    ///     P: 'static + Send + EventParser,
    /// {
    ///     farm.promote(bot).await;
    /// }
    /// ```
    pub async fn promote(&self, ghost: FarmGhost<C>) -> Option<(FarmBot<C>, EventStream<P>)> {
        let user_id = ghost.user_id();
        let claim = self
            .exclusively(
                move |farm: Self| async move { farm.state.router.claim_ghost_as_bot(user_id) },
            )
            .await?;

        Some(self.hand_out(claim))
    }

    /// Take the bot handle and its [`EventStream`] out of the farm.
    ///
    /// This is a one-shot operation: the internal event receiver is consumed and cannot be taken
    /// again. Panics if the bot was already taken or deleted, or was prepared as a ghost afterwards.
    /// Use [`take_bot_checked`](Self::take_bot_checked) to avoid the panic.
    ///
    /// ```
    /// # use simploxide_client::{EventParser, bot::farm::{BotId, RunningFarm}, client_api::ClientApi};
    /// fn take<C, P>(farm: &RunningFarm<C, P>, bot: BotId)
    /// where
    ///     C: 'static + ClientApi,
    ///     C::Error: 'static + Send,
    ///     P: 'static + Send + EventParser,
    /// {
    ///     farm.take_bot(bot);
    /// }
    /// ```
    ///
    /// The id of a ghost, as [`prepare_ghost`](BotFarm::prepare_ghost) returns it, is rejected:
    ///
    /// ```compile_fail,E0308
    /// # use simploxide_client::{EventParser, bot::farm::RunningFarm, client_api::ClientApi, id::UserId};
    /// fn take<C, P>(farm: &RunningFarm<C, P>, ghost: UserId)
    /// where
    ///     C: 'static + ClientApi,
    ///     C::Error: 'static + Send,
    ///     P: 'static + Send + EventParser,
    /// {
    ///     farm.take_bot(ghost);
    /// }
    /// ```
    pub fn take_bot(&self, bot_id: BotId) -> (FarmBot<C>, EventStream<P>) {
        self.take_bot_checked(bot_id).unwrap_or_else(|| {
            panic!("The bot {bot_id} was already taken, deleted, or prepared as a ghost afterwards")
        })
    }

    /// Non-panicking variant of [`take_bot`](Self::take_bot). Returns `None` if the bot is gone or
    /// was already taken.
    pub fn take_bot_checked(&self, bot_id: BotId) -> Option<(FarmBot<C>, EventStream<P>)> {
        let user_id = UserId::from(bot_id);

        self.state
            .bots
            .get_mut(&user_id)
            .and_then(|mut chan| chan.take_receiver())
            .map(|receiver| self.make_bot(user_id, receiver))
    }

    #[allow(clippy::type_complexity)]
    /// Create a new SimpleX user, as a bot, and return its handle and event stream.
    ///
    /// An existing user with this name is initialised with the `settings` and returned as a bot, so
    /// a ghost gets promoted. See [what a launch changes](BotSettings#what-a-launch-changes).
    /// This fails with [`CreateError::BotAlreadyTaken`] for a bot whose event stream was taken and
    /// is still alive. A prepared bot keeps the events it has received. If the initialisation of a
    /// ghost fails, it stays a ghost, and the events received meanwhile go to the general stream.
    /// A dispatcher gives the stream back in [`Stopped::events`](crate::Stopped::events): drop or
    /// [close](EventStream::close) it before you start the bot again.
    ///
    /// Unlike `prepare_bot`, this is available at runtime after [`run`](crate::bot::BotFarm::run).
    /// In order to route events correctly **all** event streams are paused and don't receive any
    /// events until the user is found or created. Events of the new bot wait in its stream while
    /// it is being initialised.
    ///
    /// Calls that create or delete users run one at a time, so this waits for the ones that
    /// started earlier. A call that is cancelled [continues in the background](self#cancellation).
    pub async fn create_bot(
        &self,
        settings: BotSettings,
    ) -> Result<(FarmBot<C>, EventStream<P>), CreateError<C::Error>> {
        let claim = self
            .exclusively(
                move |farm: Self| async move { farm.create_bot_locked(settings, None).await },
            )
            .await?;

        Ok(self.hand_out(claim))
    }

    async fn create_bot_locked(
        &self,
        mut settings: BotSettings,
        hint: Option<Vec<UserInfo>>,
    ) -> Result<demux::Claim<P>, CreateError<C::Error>> {
        let pause = self.state.router.pause().await;
        let user = self.find_or_create(&mut settings, hint).await?;
        let claim = self.state.router.claim_bot(user.user_id, user.is_new)?;
        // The user has its route now. Its setup may be slow
        drop(pause);
        self.initialise(user, settings).await?;

        Ok(claim)
    }

    /// Return the existing bot if a user with the given display name is already known, otherwise
    /// create one via [`create_bot`](Self::create_bot).
    ///
    /// A ghost, such as a user that is older than this farm instance and wasn't prepared as a bot,
    /// is promoted and initialised with the `settings`. A bot that was prepared is returned as it
    /// is. See [what a launch changes](BotSettings#what-a-launch-changes).
    ///
    /// Calls that create or delete users run one at a time, so this waits for the ones that
    /// started earlier. A call that is cancelled [continues in the background](self#cancellation).
    pub async fn get_or_create_bot(
        &self,
        settings: BotSettings,
    ) -> Result<(FarmBot<C>, EventStream<P>), CreateError<C::Error>> {
        let claim = self
            .exclusively(
                move |farm: Self| async move { farm.get_or_create_bot_locked(settings).await },
            )
            .await?;

        Ok(self.hand_out(claim))
    }

    async fn get_or_create_bot_locked(
        &self,
        settings: BotSettings,
    ) -> Result<demux::Claim<P>, CreateError<C::Error>> {
        if settings.display_name.matches(&self.state.farm_name) {
            return Err(CreateError::FarmUser);
        }

        let resp = self.state.client.users().await?;

        let user_id = resp.iter().find_map(|info| {
            (settings
                .display_name
                .matches_new(&info.user.profile.display_name))
            .then_some(UserId::from(info))
        });

        if let Some(user_id) = user_id
            && self
                .state
                .bots
                .get(&user_id)
                .is_some_and(|channel| channel.is_prepared_bot())
        {
            return self.state.router.claim_bot(user_id, false);
        }

        self.create_bot_locked(settings, Some(resp)).await
    }

    /// Create a new SimpleX user, register it as a ghost, and return a handle to it.
    ///
    /// The ghost's events are routed to the general [`EventStream`] returned when running a farm.
    ///
    /// An existing user with this name is initialised with the `settings`. This fails for a bot
    /// with [`CreateError::GhostIsBot`].
    ///
    /// A call that is cancelled [continues in the background](self#cancellation).
    pub async fn create_ghost(
        &self,
        settings: BotSettings,
    ) -> Result<FarmGhost<C>, CreateError<C::Error>> {
        let user_id = self
            .exclusively(
                move |farm: Self| async move { farm.create_ghost_locked(settings, None).await },
            )
            .await?;

        Ok(self.make_ghost(user_id))
    }

    async fn create_ghost_locked(
        &self,
        mut settings: BotSettings,
        hint: Option<Vec<UserInfo>>,
    ) -> Result<UserId, CreateError<C::Error>> {
        let pause = self.state.router.pause().await;
        let user = self.find_or_create(&mut settings, hint).await?;
        let user_id = user.user_id;
        self.state.router.set_ghost(user_id)?;
        drop(pause);
        self.initialise(user, settings).await?;

        Ok(user_id)
    }

    /// Return a ghost handle for the named user if it already exists, otherwise create one via
    /// [`create_ghost`](Self::create_ghost).
    ///
    /// Like [`get_or_create_bot`](Self::get_or_create_bot), this waits for the calls that create or
    /// delete users and that started earlier. A call that is cancelled
    /// [continues in the background](self#cancellation).
    pub async fn get_or_create_ghost(
        &self,
        settings: BotSettings,
    ) -> Result<FarmGhost<C>, CreateError<C::Error>> {
        let user_id = self
            .exclusively(move |farm: Self| async move {
                farm.get_or_create_ghost_locked(settings).await
            })
            .await?;

        Ok(self.make_ghost(user_id))
    }

    async fn get_or_create_ghost_locked(
        &self,
        settings: BotSettings,
    ) -> Result<UserId, CreateError<C::Error>> {
        if settings.display_name.matches(&self.state.farm_name) {
            return Err(CreateError::FarmUser);
        }

        let resp = self.state.client.users().await?;

        let user_id = resp.iter().find_map(|info| {
            (settings
                .display_name
                .matches_new(&info.user.profile.display_name))
            .then_some(UserId::from(&info.user))
        });

        if let Some(user_id) = user_id
            && self.state.bots.contains_key(&user_id)
        {
            self.state.router.set_ghost(user_id)?;
            return Ok(user_id);
        }

        self.create_ghost_locked(settings, Some(resp)).await
    }

    /// Permanently delete a user and remove it from the routing table.
    ///
    /// Any [`FarmBot`] and [`FarmGhost`] handles of this user remain alive but all subsequent
    /// commands on them will fail with an API error.
    ///
    /// The farm user can't be deleted, this fails with the `CantDeleteActiveUser` chat error.
    ///
    /// A call that is cancelled [continues in the background](self#cancellation).
    pub async fn delete(&self, user_id: impl Into<UserId>) -> Result<(), C::Error> {
        let user_id = user_id.into();

        self.exclusively(move |farm: Self| async move { farm.delete_locked(user_id).await })
            .await
    }

    async fn delete_locked(&self, user_id: UserId) -> Result<(), C::Error> {
        let deleted = self
            .state
            .client
            .api_delete_user(ApiDeleteUser {
                user_id: user_id.raw(),
                del_smp_queues: true,
                view_pwd: None,
            })
            .await;

        // An earlier cancelled call, or something else, may have deleted the user already
        let is_gone = deleted.is_ok()
            || self
                .state
                .client
                .users()
                .await
                .is_ok_and(|users| users.iter().all(|info| info.user.user_id != user_id.raw()));

        if is_gone {
            self.forget(user_id);
        }

        deleted.map(drop)
    }

    /// Find the user of the `settings` or create it
    async fn find_or_create(
        &self,
        settings: &mut BotSettings,
        hint: Option<Vec<UserInfo>>,
    ) -> Result<Found, CreateError<C::Error>> {
        let mut known_users = match hint {
            Some(hint) => hint,
            None => self.state.client.users().await?,
        };

        loop {
            if settings.display_name.matches(&self.state.farm_name) {
                return Err(CreateError::FarmUser);
            }

            if let Some(user) = settings.display_name.match_user(&mut known_users) {
                return Ok(Found {
                    user_id: UserId::from(&*user),
                    profile_link: user.profile.contact_link.clone(),
                    is_new: false,
                });
            }

            if let Some(user) = Bot::create_user(&self.state.client, settings).await? {
                let user_id = UserId::from(&user);
                // SimpleX may reuse the id of a user that was deleted without the farm
                self.forget(user_id);

                return Ok(Found {
                    user_id,
                    profile_link: None,
                    is_new: true,
                });
            }
        }
    }

    /// Apply the `settings` to a user. A new user is deleted if that fails
    async fn initialise(
        &self,
        user: Found,
        settings: BotSettings,
    ) -> Result<(), CreateError<C::Error>> {
        let bot = Bot::new(
            self.state.client.delegate_to::<BotRole>(user.user_id),
            user.user_id,
            self.profile_lock(user.user_id),
        );

        if let Err(e) = bot.apply(settings, user.profile_link).await {
            if user.is_new
                && let Err(err) = self.delete_locked(user.user_id).await
            {
                log::warn!("Failed to delete incorrectly initialized bot: {err}");
            }

            return Err(e.into());
        }

        Ok(())
    }

    /// Give the bot of a claim to the caller, which makes the claim final. A claim that nobody
    /// receives, because the call was cancelled, is undone
    fn hand_out(&self, claim: demux::Claim<P>) -> (FarmBot<C>, EventStream<P>) {
        let user_id = claim.user_id();
        self.make_bot(user_id, claim.keep())
    }

    fn make_bot(
        &self,
        user_id: UserId,
        receiver: UnboundedReceiver<P>,
    ) -> (FarmBot<C>, EventStream<P>) {
        let bot_client = self.state.client.delegate_to(user_id);
        let stream = EventStream::from(receiver);

        // One download table for all handles, so downloads of ghosts survive their promotion
        #[cfg(feature = "xftp")]
        let (bot_client, stream) = {
            let mut stream = stream;
            stream.add_hook(self.state.xftp.clone());
            let client = crate::xftp::XftpClient::new(bot_client, self.state.xftp.clone());
            (client, stream)
        };

        (
            Bot::new(bot_client, user_id, self.profile_lock(user_id)),
            stream,
        )
    }

    fn make_ghost(&self, user_id: UserId) -> FarmGhost<C> {
        let ghost_client = self.state.client.delegate_to(user_id);

        #[cfg(feature = "xftp")]
        let ghost_client = crate::xftp::XftpClient::new(ghost_client, self.state.xftp.clone());

        Bot::new(ghost_client, user_id, self.profile_lock(user_id))
    }

    fn profile_lock(&self, user_id: UserId) -> Arc<Mutex<()>> {
        self.state.profile_locks.entry(user_id).or_default().clone()
    }

    /// Drop what the farm keeps for a user
    fn forget(&self, user_id: UserId) {
        self.state.bots.remove(&user_id);
        self.state.profile_locks.remove(&user_id);
    }
}

pub struct Init<C, P> {
    client: C,
    events: EventStream<P>,
    farm_id: UserId,
    farm_name: String,
    bots: BotMap<P>,
    cache: Cache,
}

#[derive(Default)]
struct Cache {
    users: HashMap<String, User>,
    /// Set while a call changes the users
    is_stale: bool,
}

impl Cache {
    /// Cache all users but the farm user. Those without a route are ghosts
    fn load<P>(&mut self, users: &[UserInfo], farm_id: UserId, bots: &BotMap<P>) {
        self.users.clear();

        for info in users {
            let user_id = UserId::from(info);

            if user_id != farm_id {
                bots.entry(user_id).or_insert(Channel::Ghost);
                self.users
                    .insert(info.user.profile.display_name.clone(), info.user.clone());
            }
        }

        bots.retain(|id, _| users.iter().any(|info| UserId::from(info) == *id));
        self.is_stale = false;
    }

    fn deactivate_all(&mut self) {
        self.users
            .values_mut()
            .for_each(|user| user.active_user = false);
    }

    fn find(&self, name: &BotName) -> Option<&User> {
        match name {
            BotName::Current(name) => self.users.get(name),
            BotName::Rename { from, to } => self
                .users
                .get(to)
                .or_else(|| from.iter().find_map(|old| self.users.get(old))),
        }
    }
}

impl std::ops::Deref for Cache {
    type Target = HashMap<String, User>;

    fn deref(&self) -> &Self::Target {
        &self.users
    }
}

impl std::ops::DerefMut for Cache {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.users
    }
}

impl<C: ClientApi, P> Clone for Running<C, P> {
    fn clone(&self) -> Self {
        Self {
            farm_name: self.farm_name.clone(),
            client: self.client.clone(),
            router: self.router.clone(),
            bots: self.bots.clone(),
            creation: self.creation.clone(),
            profile_locks: self.profile_locks.clone(),
            #[cfg(feature = "xftp")]
            xftp: self.xftp.clone(),
        }
    }
}

pub struct Running<C: ClientApi, P> {
    farm_name: String,
    client: DelegateClient<C>,
    router: demux::Router<P>,
    bots: Arc<BotMap<P>>,
    /// Held while users are listed, created, initialised or deleted
    creation: Arc<Mutex<()>>,
    /// Shared by all handles of a user
    profile_locks: Arc<demux::FxDashMap<UserId, Arc<Mutex<()>>>>,
    #[cfg(feature = "xftp")]
    xftp: Arc<crate::xftp::XftpManager>,
}

pub struct DelegateClient<C: ClientApi, R = BotRole> {
    user_id: UserId,
    sender: DelegateSender<C>,
    role: PhantomData<R>,
}

impl<C: ClientApi, R> Clone for DelegateClient<C, R> {
    fn clone(&self) -> Self {
        Self {
            user_id: self.user_id,
            sender: self.sender.clone(),
            role: PhantomData,
        }
    }
}

impl<C: ClientApi> DelegateClient<C> {
    fn new(user_id: UserId) -> (Self, DelegateReceiver<C>) {
        let (sender, receiver) = mpsc::unbounded_channel();
        let client = Self {
            user_id,
            sender,
            role: PhantomData,
        };

        (client, receiver)
    }

    fn delegate_to<R>(&self, user_id: UserId) -> DelegateClient<C, R> {
        DelegateClient {
            user_id,
            sender: self.sender.clone(),
            role: PhantomData,
        }
    }
}

impl<C: ClientApi, R: Send + Sync> ClientApi for DelegateClient<C, R>
where
    C::Error: Send,
{
    type ResponseShape<'de, T: 'de + Deserialize<'de>> = C::ResponseShape<'de, T>;
    type Error = C::Error;

    async fn send_raw(&self, cmd: String) -> Result<String, Self::Error> {
        let (responder, response) = oneshot::channel();

        let request = DelegateRequest::new(self.user_id, cmd, responder);

        self.sender
            .send(request)
            .expect("Delegate client cannot outlive background task");

        response
            .await
            .expect("Delegate client cannot outlive background task")
    }
}

#[derive(Debug)]
pub enum CreateError<E> {
    /// Farm user cannot be interacted with directly
    FarmUser,
    /// Ghost cannot be craeted because bot with same name already exists
    GhostIsBot,
    /// The bot already exists and was already taken with the `take_bot`
    BotAlreadyTaken,
    Api(E),
}

impl<E> From<E> for CreateError<E> {
    fn from(value: E) -> Self {
        Self::Api(value)
    }
}

impl<E> std::fmt::Display for CreateError<E>
where
    E: std::fmt::Display,
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::FarmUser => write!(
                f,
                "Attempt to create a farm user. Farm user is special and cannot be interacted with directly"
            ),
            Self::GhostIsBot => write!(
                f,
                "Cannot create a ghost because the bot user with the same name already exists"
            ),
            Self::BotAlreadyTaken => {
                write!(
                    f,
                    "The bot already exists and has been taken from the farm. Cannot recreate operational bots"
                )
            }
            Self::Api(e) => write!(f, "{e:#}"),
        }
    }
}

impl<E: 'static + std::error::Error> std::error::Error for CreateError<E> {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        if let Self::Api(err) = self {
            Some(err)
        } else {
            None
        }
    }
}

struct DelegateRequest<C: ClientApi> {
    /// Defines the order
    sender: UserId,
    user: RequiredUser,
    changes_active_user: bool,
    cmd: String,
    responder: oneshot::Sender<Result<String, C::Error>>,
}

impl<C: ClientApi> DelegateRequest<C> {
    /// Classifies the command string, because wrappers of [`DelegateClient`] don't have to forward
    /// the typed methods of [`ClientApi`]
    fn new(
        sender: UserId,
        cmd: String,
        responder: oneshot::Sender<Result<String, C::Error>>,
    ) -> Self {
        let user = if cmd == "/users" || cmd.starts_with("/freceive ") {
            RequiredUser::Any
        } else {
            RequiredUser::Sender
        };

        let changes_active_user = ["/_create user ", "/_user ", "/_delete user "]
            .iter()
            .any(|prefix| cmd.starts_with(prefix));

        Self {
            sender,
            user,
            changes_active_user,
            cmd,
            responder,
        }
    }
}

enum RequiredUser {
    Sender,
    Any,
}

type DelegateSender<C> = UnboundedSender<DelegateRequest<C>>;
type DelegateReceiver<C> = UnboundedReceiver<DelegateRequest<C>>;

struct Found {
    user_id: UserId,
    profile_link: Option<String>,
    is_new: bool,
}

/// SimpleX refuses to delete the farm user only while it is active and not the only user. The farm
/// refuses always, also to its bots, with the same error
fn farm_user_deletion(farm_id: UserId) -> BadResponseError {
    BadResponseError::ChatError(Arc::new(ChatError::Error {
        error_type: ChatErrorType::CantDeleteActiveUser {
            user_id: farm_id.raw(),
            undocumented: Default::default(),
        },
        undocumented: Default::default(),
    }))
}
