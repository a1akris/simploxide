//! Events demultiplexer

use dashmap::Entry;
use tokio::sync::{
    mpsc::{self, UnboundedReceiver, UnboundedSender, WeakUnboundedSender},
    oneshot,
};

use std::sync::Arc;

use super::CreateError;
use crate::{EventParser, EventStream, id::UserId};

/// The file downloads of the farm. The router completes them, so they don't depend on the streams
#[cfg(feature = "xftp")]
pub type Downloads = Arc<crate::xftp::XftpManager>;
#[cfg(not(feature = "xftp"))]
#[derive(Debug, Clone, Default)]
pub struct Downloads {}

type Suspender = UnboundedSender<Suspension>;
type Blocker = UnboundedReceiver<Suspension>;
pub type FxDashMap<K, V> = dashmap::DashMap<K, V, rustc_hash::FxBuildHasher>;
pub type BotMap<P> = FxDashMap<UserId, Channel<P>>;

pub fn start<P: 'static + Send + EventParser>(
    map: Arc<BotMap<P>>,
    downloads: Downloads,
    global_stream: EventStream<P>,
) -> (Router<P>, EventStream<P>) {
    let (sender, receiver) = mpsc::unbounded_channel();
    let (suspender, blocker): (Suspender, Blocker) = mpsc::unbounded_channel();
    let router = Router {
        map: map.clone(),
        suspender,
        general: sender.downgrade(),
    };

    tokio::spawn(Box::pin(task(
        map,
        downloads,
        blocker,
        sender,
        global_stream,
    )));
    (router, EventStream::from(receiver))
}

/// The handle of the routing task
pub struct Router<P> {
    map: Arc<BotMap<P>>,
    suspender: Suspender,
    general: WeakUnboundedSender<P>,
}

impl<P> Clone for Router<P> {
    fn clone(&self) -> Self {
        Self {
            map: self.map.clone(),
            suspender: self.suspender.clone(),
            general: self.general.clone(),
        }
    }
}

impl<P> Router<P> {
    /// Stop routing events until the returned value is dropped
    pub async fn pause(&self) -> Pause {
        let (resume, resumed) = oneshot::channel();
        let (paused, confirmation) = oneshot::channel();
        let _ = self.suspender.send(Suspension { paused, resumed });
        // Fails only if the routing task has ended, then there is nothing to wait for
        let _ = confirmation.await;

        Pause { _resume: resume }
    }

    /// Route the events of a user to a bot that is about to be initialised or handed out. `is_new`
    /// says that the user was just created, so none of its events went to the general stream
    pub fn claim_bot<E>(&self, user_id: UserId, is_new: bool) -> Result<Claim<P>, CreateError<E>> {
        match self.map.entry(user_id) {
            Entry::Occupied(mut occupied) => {
                if occupied.get().is_running_bot() {
                    return Err(CreateError::BotAlreadyTaken);
                }

                // A prepared bot keeps its route and the events that wait there
                if let Channel::Bot(pipe) = occupied.get_mut()
                    && let Some(sender) = &pipe.sender
                    && let Some(stream) = pipe.receiver.take()
                {
                    let route = sender.downgrade();
                    drop(occupied);
                    return Ok(self.claim(user_id, stream, route, Restore::Receiver));
                }

                let was_ghost = occupied.get().was_ghost();
                let (channel, stream, route) = Channel::new_running_bot(was_ghost);
                let previous = occupied.insert(channel);
                drop(occupied);
                Ok(self.claim(user_id, stream, route, Restore::Route(previous)))
            }
            Entry::Vacant(vacant) => {
                // An older user without a route was a ghost: its events had no other place to go
                let (channel, stream, route) = Channel::new_running_bot(!is_new);
                drop(vacant.insert(channel));
                Ok(self.claim(user_id, stream, route, Restore::Route(Channel::Ghost)))
            }
        }
    }

    /// Like [`Self::claim_bot`], but only for a ghost
    pub fn claim_ghost_as_bot(&self, user_id: UserId) -> Option<Claim<P>> {
        let Entry::Occupied(mut occupied) = self.map.entry(user_id) else {
            return None;
        };

        if occupied.get().is_bot() {
            return None;
        }

        let (channel, stream, route) = Channel::new_running_bot(true);
        let previous = occupied.insert(channel);
        drop(occupied);

        Some(self.claim(user_id, stream, route, Restore::Route(previous)))
    }

    /// Make a user a ghost, unless it is a bot
    pub fn set_ghost<E>(&self, user_id: UserId) -> Result<(), CreateError<E>> {
        match self.map.entry(user_id) {
            Entry::Occupied(occupied) if occupied.get().is_bot() => Err(CreateError::GhostIsBot),
            entry => {
                drop(entry.insert(Channel::Ghost));
                Ok(())
            }
        }
    }

    fn claim(
        &self,
        user_id: UserId,
        stream: UnboundedReceiver<P>,
        route: WeakUnboundedSender<P>,
        restore: Restore<P>,
    ) -> Claim<P> {
        self.close_if_ended(user_id);

        Claim {
            router: self.clone(),
            user_id,
            stream: Some(stream),
            route,
            restore: Some(restore),
        }
    }

    fn close_if_ended(&self, user_id: UserId) {
        // The routing task closes the suspender before the channels, so it can't miss a channel
        // unnoticed
        if self.suspender.is_closed()
            && let Some(mut channel) = self.map.get_mut(&user_id)
        {
            channel.close();
        }
    }
}

/// Routing is paused until this is dropped
#[must_use = "routing resumes as soon as the pause is dropped"]
pub struct Pause {
    _resume: oneshot::Sender<()>,
}

struct Suspension {
    paused: oneshot::Sender<()>,
    resumed: oneshot::Receiver<()>,
}

/// The route of a bot that wasn't handed out yet. Dropping it without [`Claim::keep`] restores the
/// previous route
pub struct Claim<P> {
    router: Router<P>,
    user_id: UserId,
    stream: Option<UnboundedReceiver<P>>,
    /// Identifies the route of this claim. Another one may be there by the time it is dropped
    route: WeakUnboundedSender<P>,
    restore: Option<Restore<P>>,
}

enum Restore<P> {
    /// Give the stream back to the prepared bot
    Receiver,
    Route(Channel<P>),
}

impl<P> Claim<P> {
    pub fn user_id(&self) -> UserId {
        self.user_id
    }

    /// Returns the stream of the bot
    pub fn keep(mut self) -> UnboundedReceiver<P> {
        self.restore = None;
        self.stream
            .take()
            .expect("Only taken here and when dropped")
    }
}

impl<P> Drop for Claim<P> {
    fn drop(&mut self) {
        let Some(restore) = self.restore.take() else {
            return;
        };

        // The entry stays locked, so the routing task can't overtake the waiting events
        let Entry::Occupied(mut occupied) = self.router.map.entry(self.user_id) else {
            return;
        };

        let Some(route) = self.route.upgrade() else {
            return;
        };

        match occupied.get_mut() {
            Channel::Bot(pipe) if pipe.is_fed_by(&route) => match restore {
                Restore::Receiver => pipe.receiver = self.stream.take(),
                Restore::Route(previous) => {
                    if matches!(previous, Channel::Ghost)
                        && let Some(mut stream) = self.stream.take()
                        && let Some(general) = self.router.general.upgrade()
                    {
                        while let Ok(ev) = stream.try_recv() {
                            let _ = general.send(ev);
                        }
                    }

                    occupied.insert(previous);
                }
            },
            _ => (),
        }
    }
}

async fn task<P: 'static + Send + EventParser>(
    map: Arc<BotMap<P>>,
    downloads: Downloads,
    mut blocker: Blocker,
    fallback_sender: UnboundedSender<P>,
    global_stream: EventStream<P>,
) {
    // TODO: investigate if there are use-cases for global hooks
    let mut receiver = global_stream.into_receiver();

    loop {
        tokio::select! {
            biased;

            Some(suspension) = blocker.recv() => {
                let _ = suspension.paused.send(());
                let _ = suspension.resumed.await;
            }

            ev = receiver.recv() => match ev {
                Some(ev) => {
                    observe(&downloads, &ev);

                    if let Err(ev) = try_demux(&map, ev) {
                        let _ = fallback_sender.send(ev);
                    }
                }
                None => break,
            }
        }
    }

    blocker.close();
    end(&downloads);
    map.iter_mut().for_each(|mut channel| channel.close());
    while blocker.recv().await.is_some() {}
}

/// Events that don't parse are left to the streams, which report the error
#[cfg(feature = "xftp")]
fn observe<P: EventParser>(downloads: &Downloads, ev: &P) {
    if !downloads.is_idle()
        && let Ok(kind) = ev.parse_kind()
        && downloads.wants(kind)
        && let Ok(event) = ev.parse_event()
    {
        downloads.observe(event);
    }
}

#[cfg(not(feature = "xftp"))]
fn observe<P>(_: &Downloads, _: &P) {}

#[cfg(feature = "xftp")]
fn end(downloads: &Downloads) {
    downloads.end();
}

#[cfg(not(feature = "xftp"))]
fn end(_: &Downloads) {}

fn try_demux<P: 'static + Send + EventParser>(map: &Arc<BotMap<P>>, ev: P) -> Result<(), P> {
    let Ok(Some(id)) = ev.parse_user_id() else {
        return Err(ev);
    };

    let Some(entry) = map.get(&id) else {
        return Err(ev);
    };

    if let Channel::Bot(pipe) = entry.value() {
        pipe.send(ev);
        Ok(())
    } else {
        Err(ev)
    }
}

pub enum Channel<P> {
    Ghost,
    Bot(Pipe<P>),
}

impl<P> Channel<P> {
    pub fn new_bot() -> Self {
        let (tx, rx) = mpsc::unbounded_channel();
        Self::Bot(Pipe::new(tx, rx))
    }

    /// A bot channel whose receiver already belongs to the caller
    fn new_running_bot(was_ghost: bool) -> (Self, UnboundedReceiver<P>, WeakUnboundedSender<P>) {
        let (tx, rx) = mpsc::unbounded_channel();
        let route = tx.downgrade();
        let pipe = Pipe {
            sender: Some(tx),
            receiver: None,
            was_ghost,
        };

        (Self::Bot(pipe), rx, route)
    }

    pub fn take_receiver(&mut self) -> Option<UnboundedReceiver<P>> {
        match self {
            Self::Ghost => None,
            Self::Bot(pipe) => pipe.take_receiver(),
        }
    }

    fn close(&mut self) {
        if let Self::Bot(pipe) = self {
            pipe.sender = None;
        }
    }

    pub fn is_bot(&self) -> bool {
        matches!(self, Self::Bot(_))
    }

    /// The user is a ghost, or was one before it became a bot
    pub fn was_ghost(&self) -> bool {
        match self {
            Self::Ghost => true,
            Self::Bot(pipe) => pipe.was_ghost,
        }
    }

    /// A bot whose stream wasn't taken yet
    pub fn is_prepared_bot(&self) -> bool {
        matches!(self, Self::Bot(pipe) if pipe.receiver.is_some())
    }

    /// A bot whose stream was taken and is still alive
    pub fn is_running_bot(&self) -> bool {
        matches!(self, Self::Bot(pipe) if pipe.is_running())
    }
}

pub struct Pipe<P> {
    sender: Option<UnboundedSender<P>>,
    receiver: Option<UnboundedReceiver<P>>,
    /// Events of the user may have gone to the general stream
    was_ghost: bool,
}

impl<P> Pipe<P> {
    fn new(sender: UnboundedSender<P>, receiver: UnboundedReceiver<P>) -> Self {
        Self {
            sender: Some(sender),
            receiver: Some(receiver),
            was_ghost: false,
        }
    }

    fn is_fed_by(&self, route: &UnboundedSender<P>) -> bool {
        self.sender.as_ref().is_some_and(|s| s.same_channel(route))
    }

    fn is_running(&self) -> bool {
        self.receiver.is_none() && self.sender.as_ref().is_some_and(|s| !s.is_closed())
    }

    pub fn send(&self, ev: P) {
        if let Some(sender) = &self.sender {
            let _ = sender.send(ev);
        }
    }

    pub fn take_receiver(&mut self) -> Option<UnboundedReceiver<P>> {
        self.receiver.take()
    }
}

#[cfg(test)]
mod tests {
    use futures::FutureExt as _;

    use std::{convert::Infallible, time::Duration};

    use super::*;
    use crate::{Event, EventKind};

    const DEADLINE: Duration = Duration::from_secs(5);

    struct UserEvent(UserId);

    impl EventParser for UserEvent {
        type Error = Infallible;

        fn parse_kind(&self) -> Result<EventKind, Self::Error> {
            unreachable!("The router only looks at the user id")
        }

        fn parse_user_id(&self) -> Result<Option<UserId>, Self::Error> {
            Ok(Some(self.0))
        }

        fn parse_event(&self) -> Result<Event, Self::Error> {
            unreachable!("The router only looks at the user id")
        }
    }

    struct Routing {
        router: Router<UserEvent>,
        backend: UnboundedSender<UserEvent>,
        general: UnboundedReceiver<UserEvent>,
    }

    impl Routing {
        fn start() -> Self {
            let (backend, events) = mpsc::unbounded_channel();
            let events = EventStream::from(events);
            let (router, general) = start(Arc::default(), Default::default(), events);

            Self {
                router,
                backend,
                general: general.into_receiver(),
            }
        }
    }

    fn claim(router: &Router<UserEvent>, user_id: i64) -> Claim<UserEvent> {
        let claim = router.claim_bot::<Infallible>(UserId::from_raw(user_id), true);
        claim.ok().unwrap()
    }

    fn bot(router: &Router<UserEvent>, user_id: i64) -> UnboundedReceiver<UserEvent> {
        claim(router, user_id).keep()
    }

    fn event_of(user_id: i64) -> UserEvent {
        UserEvent(UserId::from_raw(user_id))
    }

    async fn next(stream: &mut UnboundedReceiver<UserEvent>) -> Option<UserEvent> {
        tokio::time::timeout(DEADLINE, stream.recv())
            .await
            .expect("The stream neither yielded an event nor ended")
    }

    #[tokio::test]
    async fn events_reach_bots_after_the_farm_is_dropped() {
        const BOT: i64 = 1;

        let routing = Routing::start();
        let mut stream = bot(&routing.router, BOT);
        drop(routing.router);

        assert!(routing.backend.send(event_of(BOT)).is_ok());

        assert!(next(&mut stream).await.is_some());
    }

    #[tokio::test]
    async fn bot_streams_end_when_the_backend_is_gone() {
        const BOT: i64 = 1;

        let mut routing = Routing::start();
        let mut stream = bot(&routing.router, BOT);

        drop(routing.backend);

        assert!(next(&mut routing.general).await.is_none());
        assert!(next(&mut stream).await.is_none());
    }

    #[tokio::test]
    async fn streams_of_bots_registered_after_the_backend_is_gone_are_ended() {
        const LATE_BOT: i64 = 1;

        let mut routing = Routing::start();
        drop(routing.backend);
        assert!(next(&mut routing.general).await.is_none());

        let mut stream = bot(&routing.router, LATE_BOT);

        assert!(next(&mut stream).await.is_none());
    }

    #[tokio::test]
    async fn a_pause_is_confirmed_by_the_routing_task() {
        let routing = Routing::start();

        let pause = routing.router.pause();

        // The task had no chance to run yet
        assert!(pause.now_or_never().is_none());
    }

    #[tokio::test]
    async fn waiting_events_of_a_ghost_go_to_the_general_stream_if_it_stays_one() {
        const USER: i64 = 1;

        let mut routing = Routing::start();
        let claim = claim(&routing.router, USER);
        routing.backend.send(event_of(USER)).ok().unwrap();
        tokio::task::yield_now().await;

        drop(claim);

        assert!(routing.general.try_recv().is_ok());
    }

    #[tokio::test]
    async fn a_claim_that_is_dropped_late_leaves_a_newer_route() {
        const REUSED_ID: i64 = 1;

        let routing = Routing::start();
        let old = claim(&routing.router, REUSED_ID);
        routing.router.map.remove(&UserId::from_raw(REUSED_ID));
        let mut stream = bot(&routing.router, REUSED_ID);

        drop(old);
        routing.backend.send(event_of(REUSED_ID)).ok().unwrap();

        assert!(next(&mut stream).await.is_some());
    }
}
