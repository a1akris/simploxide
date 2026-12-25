//! Random operations on a running farm against a simulated SimpleX

use serde_json::{Value, json};
use simploxide_api_types::client_api::{ClientApiError, FfiResponseShape};
use tokio::task::JoinHandle;

use std::{
    collections::{BTreeMap, HashSet},
    convert::Infallible,
    sync::{
        Mutex as StdMutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

use super::*;
use crate::{Event, EventKind};

const RUN_TIME: Duration = Duration::from_secs(20);
/// An operation that takes longer is stuck
const DEADLINE: Duration = Duration::from_secs(20);
const MAX_CANCELLATION_DELAY_US: u64 = 12_000;
const WORKERS: u64 = 12;
/// Few, so that the workers get in each other's way
const NAMES: u64 = 8;
const PREPARED: u64 = 4;
const EVENTS_PER_BURST: usize = 20;
const BURST_INTERVAL: Duration = Duration::from_micros(300);
/// Events go to this many of the newest users
const ACTIVE_USERS: u64 = 12;
const FARM_ID: i64 = 1;

/// Xorshift
struct Random(u64);

impl Random {
    fn below(&mut self, limit: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % limit
    }

    fn one_in(&mut self, n: u64) -> bool {
        self.below(n) == 0
    }
}

#[derive(Debug)]
struct SimError(Option<BadResponseError>);

impl std::fmt::Display for SimError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "simulated error {:?}", self.0)
    }
}

impl std::error::Error for SimError {}

impl From<BadResponseError> for SimError {
    fn from(error: BadResponseError) -> Self {
        Self(Some(error))
    }
}

impl ClientApiError for SimError {
    fn bad_response(&self) -> Option<&BadResponseError> {
        self.0.as_ref()
    }

    fn bad_response_mut(&mut self) -> Option<&mut BadResponseError> {
        self.0.as_mut()
    }
}

struct State {
    random: Random,
    users: BTreeMap<i64, String>,
    last_id: i64,
    active_id: i64,
    deleted: HashSet<i64>,
    /// Commands for a user that wasn't the active one
    misdirected: Vec<String>,
}

impl State {
    fn user(&self, id: i64) -> Value {
        let allow = json!({ "allow": "no" });
        let name = self.users.get(&id).cloned().unwrap_or_default();

        json!({
            "userId": id, "agentUserId": id, "userContactId": id, "localDisplayName": name,
            "activeUser": id == self.active_id, "activeOrder": 1,
            "profile": { "profileId": id, "displayName": name, "fullName": "", "localAlias": "" },
            "fullPreferences": {
                "timedMessages": allow, "fullDelete": allow, "reactions": allow, "voice": allow,
                "files": allow, "calls": allow, "sessions": allow, "commands": []
            },
        })
    }

    fn active_user(&self) -> Value {
        json!({ "result": { "type": "activeUser", "user": self.user(self.active_id) } })
    }

    fn run(&mut self, cmd: &str) -> Result<Value, SimError> {
        let id_at = |word| cmd.split(' ').nth(word).unwrap().parse::<i64>().unwrap();
        let error = |kind: Value| json!({ "error": { "type": "error", "errorType": kind } });

        if cmd == "/users" {
            let users = self.users.keys();
            let users: Vec<_> = users
                .map(|id| json!({ "user": self.user(*id), "unreadCount": 0 }))
                .collect();
            return Ok(json!({ "result": { "type": "usersList", "users": users } }));
        }

        if cmd == "/user" {
            return Ok(self.active_user());
        }

        if let Some(new_user) = cmd.strip_prefix("/_create user ") {
            let new_user: Value = serde_json::from_str(new_user).unwrap();
            let name = new_user["profile"]["displayName"].as_str().unwrap();

            if self.users.values().any(|taken| taken == name) {
                return Ok(error(json!({ "type": "userExists", "contactName": name })));
            }

            self.last_id += 1;
            self.active_id = self.last_id;
            self.users.insert(self.last_id, name.to_owned());
            return Ok(self.active_user());
        }

        if cmd.starts_with("/_user ") {
            if !self.users.contains_key(&id_at(1)) {
                return Ok(error(json!({ "type": "userUnknown" })));
            }

            self.active_id = id_at(1);
            return Ok(self.active_user());
        }

        if cmd.starts_with("/_delete user ") {
            if self.users.remove(&id_at(2)).is_none() {
                return Ok(error(json!({ "type": "userUnknown" })));
            }

            self.deleted.insert(id_at(2));
            return Ok(json!({ "result": { "type": "cmdOk" } }));
        }

        #[cfg(feature = "xftp")]
        if cmd.starts_with("/freceive ") {
            return Ok(crate::xftp::fixtures::response(cmd, self.active_id));
        }

        if id_at(1) != self.active_id {
            self.misdirected.push(cmd.to_owned());
        }

        if cmd.starts_with("/_show_address ") {
            let missing = json!({ "type": "userContactLinkNotFound" });
            return Ok(json!({ "error": { "type": "errorStore", "storeError": missing } }));
        }

        assert!(cmd.starts_with("/_profile "), "Unexpected command: {cmd}");

        // Fails the initialisation of some users
        if self.random.one_in(12) {
            return Err(SimError(None));
        }

        let user = self.user(id_at(1));
        Ok(json!({ "result": { "type": "userProfileNoChange", "user": user } }))
    }
}

#[derive(Clone)]
struct Simplex(Arc<StdMutex<State>>);

impl Simplex {
    fn has_user(&self, user_id: UserId) -> bool {
        self.0.lock().unwrap().users.contains_key(&user_id.raw())
    }

    fn new() -> Self {
        Self(Arc::new(StdMutex::new(State {
            random: Random(0xA5A5_1234),
            users: BTreeMap::new(),
            last_id: 0,
            active_id: 0,
            deleted: HashSet::new(),
            misdirected: Vec::new(),
        })))
    }
}

impl ClientApi for Simplex {
    type ResponseShape<'de, T: 'de + Deserialize<'de>> = FfiResponseShape<T>;
    type Error = SimError;

    async fn send_raw(&self, cmd: String) -> Result<String, SimError> {
        let delay = {
            let random = &mut self.0.lock().unwrap().random;
            random.one_in(4).then(|| random.below(1500))
        };

        match delay {
            Some(delay) => tokio::time::sleep(Duration::from_micros(delay)).await,
            None => tokio::task::yield_now().await,
        }

        let response = self.0.lock().unwrap().run(&cmd)?;
        Ok(response.to_string())
    }
}

#[derive(Clone, Copy)]
struct NumberedEvent {
    user_id: UserId,
    number: usize,
}

impl EventParser for NumberedEvent {
    type Error = Infallible;

    fn parse_kind(&self) -> Result<EventKind, Self::Error> {
        unreachable!("The test reads raw events")
    }

    fn parse_user_id(&self) -> Result<Option<UserId>, Self::Error> {
        Ok(Some(self.user_id))
    }

    fn parse_event(&self) -> Result<Event, Self::Error> {
        unreachable!("The test reads raw events")
    }
}

type Farm = RunningFarm<Simplex, NumberedEvent>;

/// Reads a stream until it ends
fn collect(stream: EventStream<NumberedEvent>) -> JoinHandle<Vec<NumberedEvent>> {
    let mut receiver = stream.into_receiver();

    tokio::spawn(async move {
        let mut events = Vec::new();
        while let Some(event) = receiver.recv().await {
            events.push(event);
        }
        events
    })
}

/// Reads the general stream until it ends. Each event has to be handled where it arrives, so the
/// farm has to give a ghost handle for its user right away
fn collect_general(
    stream: EventStream<NumberedEvent>,
    farm: Farm,
    simplex: Simplex,
) -> JoinHandle<Vec<NumberedEvent>> {
    let mut receiver = stream.into_receiver();

    tokio::spawn(async move {
        let mut events = Vec::new();
        while let Some(event) = receiver.recv().await {
            // The user may have been deleted since the event was sent
            if farm.ghost(event.user_id).is_none() {
                assert!(
                    !simplex.has_user(event.user_id),
                    "No ghost handle for an event of {:?}",
                    event.user_id
                );
            }
            events.push(event);
        }
        events
    })
}

/// Sends numbered events until the time is up and returns all of them
async fn send_events(
    simplex: Simplex,
    backend: Arc<UnboundedSender<NumberedEvent>>,
    end: Instant,
) -> Vec<NumberedEvent> {
    let mut random = Random(77);
    let mut sent = Vec::new();

    while Instant::now() < end {
        for _ in 0..EVENTS_PER_BURST {
            let newest = simplex.0.lock().unwrap().last_id;
            let age = random.below(ACTIVE_USERS) as i64;
            let event = NumberedEvent {
                user_id: UserId::from_raw((newest - age).max(FARM_ID + 1)),
                number: sent.len(),
            };

            sent.push(event);
            assert!(backend.send(event).is_ok());
        }

        tokio::time::sleep(BURST_INTERVAL).await;
    }

    sent
}

type NewBot = (FarmBot<Simplex>, EventStream<NumberedEvent>);

/// Runs a random operation and returns the bot that it started
async fn operate(farm: &Farm, random: &mut Random) -> Option<NewBot> {
    let name = format!("Bot{}", random.below(NAMES));
    let settings = BotSettings::new(name.clone());

    match random.below(10) {
        0..=2 => farm.create_bot(settings).await.ok(),
        3 => farm.get_or_create_bot(settings).await.ok(),
        4 => {
            let _ = farm.create_ghost(settings).await;
            None
        }
        5..=6 => match farm.get_or_create_ghost(settings).await {
            Ok(ghost) => farm.promote(ghost).await,
            Err(_) => None,
        },
        _ => {
            let user_id = match farm.find(&name).await.unwrap()? {
                FarmUser::Bot(bot_id) => bot_id.into(),
                FarmUser::Ghost(ghost) => ghost.user_id(),
            };
            let _ = farm.delete(user_id).await;
            None
        }
    }
}

/// Runs random operations, half of them cancelled. Returns the bots and all their events
async fn work(
    farm: Farm,
    seed: u64,
    end: Instant,
    cancelled: Arc<AtomicUsize>,
) -> Vec<(UserId, JoinHandle<Vec<NumberedEvent>>)> {
    let mut random = Random(seed);
    let mut bots = Vec::new();

    while Instant::now() < end {
        let is_cancelled = random.one_in(2);
        let limit = if is_cancelled {
            Duration::from_micros(random.below(MAX_CANCELLATION_DELAY_US))
        } else {
            DEADLINE
        };

        match tokio::time::timeout(limit, operate(&farm, &mut random)).await {
            // The stream is never dropped, so no other call may get the same bot
            Ok(Some((bot, stream))) => bots.push((bot.user_id(), collect(stream))),
            Ok(None) => (),
            Err(_) => {
                assert!(is_cancelled, "An operation is stuck");
                cancelled.fetch_add(1, Ordering::Relaxed);
            }
        }
    }

    bots
}

async fn finished<T>(task: JoinHandle<T>) -> T {
    let result = tokio::time::timeout(DEADLINE, task).await;
    result.expect("A task is stuck").unwrap()
}

/// Events of one user have to stay in order within a stream
fn assert_ordered(stream: &[NumberedEvent]) {
    let mut last_numbers = HashMap::new();

    for event in stream {
        let last = last_numbers.insert(event.user_id, event.number);
        assert!(
            last.is_none_or(|last| last < event.number),
            "Events of {:?} were reordered",
            event.user_id
        );
    }
}

async fn assert_random_operations_keep_the_farm_consistent() {
    let simplex = Simplex::new();
    let (backend, events) = mpsc::unbounded_channel();
    let mut farm = BotFarm::init("Farm", simplex.clone(), EventStream::from(events))
        .await
        .unwrap();
    for n in 0..PREPARED {
        // May hit a simulated failure
        let _ = farm.prepare_bot(BotSettings::new(format!("Bot{n}"))).await;
    }
    let (farm, general) = farm.run();
    let general = collect_general(general, farm.clone(), simplex.clone());
    let backend = Arc::new(backend);

    let end = Instant::now() + RUN_TIME;
    let cancelled = Arc::<AtomicUsize>::default();
    let sender = tokio::spawn(send_events(simplex.clone(), backend.clone(), end));
    let workers: Vec<_> = (1..=WORKERS)
        .map(|n| {
            let seed = n.wrapping_mul(0xD1B5_4A32_D192_ED03);
            tokio::spawn(work(farm.clone(), seed, end, cancelled.clone()))
        })
        .collect();

    let mut bots = Vec::new();
    for worker in workers {
        // A stuck operation fails its worker first
        bots.extend(worker.await.unwrap());
    }
    // Waits for the cancelled calls that continue in the background
    tokio::time::timeout(DEADLINE, farm.find("Nobody"))
        .await
        .expect("The farm is stuck")
        .unwrap();

    let sent = finished(sender).await;
    // Ends all streams. A bot without a backend doesn't count as running, so this has to be last
    drop(backend);
    let mut streams = vec![finished(general).await];
    let mut started = HashSet::new();
    for (user_id, events) in bots {
        assert!(started.insert(user_id), "{user_id:?} was started twice");
        streams.push(finished(events).await);
    }

    streams.iter().for_each(|stream| assert_ordered(stream));

    let mut received = HashSet::new();
    for event in streams.iter().flatten() {
        assert!(received.insert(event.number), "An event was duplicated");
    }

    let state = simplex.0.lock().unwrap();
    let is_lost = |event: &&NumberedEvent| {
        // The stream of a user that is deleted before anyone gets it is gone
        let has_no_stream =
            state.deleted.contains(&event.user_id.raw()) && !started.contains(&event.user_id);
        !received.contains(&event.number) && !has_no_stream
    };
    assert_eq!(sent.iter().filter(is_lost).count(), 0, "Events were lost");
    assert_eq!(state.misdirected, Vec::<String>::new());

    let routes: HashSet<_> = farm.state.bots.iter().map(|bot| bot.key().raw()).collect();
    let users = state.users.keys().copied().filter(|id| *id != FARM_ID);
    assert_eq!(routes, users.collect());

    assert!(cancelled.load(Ordering::Relaxed) > 0 && !started.is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 6)]
#[ignore = "Runs for 20 seconds"]
async fn random_operations_on_many_threads_keep_the_farm_consistent() {
    assert_random_operations_keep_the_farm_consistent().await;
}

#[tokio::test]
#[ignore = "Runs for 20 seconds"]
async fn random_operations_on_one_thread_keep_the_farm_consistent() {
    assert_random_operations_keep_the_farm_consistent().await;
}

#[cfg(feature = "xftp")]
mod downloads {
    use std::future::IntoFuture as _;

    use super::*;
    use crate::xftp::{DownloadError, fixtures::file_complete};

    const FILE: i64 = 7;
    const QUIET: Duration = Duration::from_millis(100);

    struct Session {
        backend: UnboundedSender<Event>,
        farm: RunningFarm<Simplex, Event>,
        /// Kept so that the farm has somewhere to send general events to
        _general: EventStream<Event>,
    }

    impl Session {
        async fn start() -> Self {
            let (backend, events) = mpsc::unbounded_channel();
            let farm = BotFarm::init("Farm", Simplex::new(), EventStream::from(events));
            let (farm, general) = farm.await.unwrap().run();

            Self {
                backend,
                farm,
                _general: general,
            }
        }

        async fn bot(&self) -> (FarmBot<Simplex>, EventStream<Event>) {
            self.farm.create_bot(BotSettings::new("Bot")).await.unwrap()
        }
    }

    /// Starts a download that then waits for its events
    macro_rules! pending_download {
        ($bot:ident) => {{
            let mut download = $bot
                .download_file(crate::id::FileId::from_raw(FILE))
                .into_future();
            assert!(
                tokio::time::timeout(QUIET, &mut download).await.is_err(),
                "The download doesn't wait"
            );
            download
        }};
    }

    #[tokio::test]
    async fn a_download_completes_after_the_stream_of_its_bot_was_dropped() {
        let session = Session::start().await;
        let (bot, events) = session.bot().await;
        let download = pending_download!(bot);

        drop(events);
        let done = file_complete(bot.user_id().raw(), FILE);
        session.backend.send(done).unwrap();

        let result = tokio::time::timeout(DEADLINE, download).await;
        assert!(result.expect("The download hangs").is_ok());
    }

    #[tokio::test]
    async fn downloads_fail_when_the_farm_deletes_their_user() {
        let session = Session::start().await;
        let (bot, _events) = session.bot().await;
        let download = pending_download!(bot);

        session.farm.delete(bot.user_id()).await.unwrap();

        let result = tokio::time::timeout(DEADLINE, download).await;
        assert!(matches!(
            result.expect("The download hangs"),
            Err(DownloadError::EventsEnded(_))
        ));
    }

    #[tokio::test]
    async fn downloads_fail_when_the_backend_is_gone() {
        let session = Session::start().await;
        let (bot, _events) = session.bot().await;
        let download = pending_download!(bot);

        drop(session.backend);

        let result = tokio::time::timeout(DEADLINE, download).await;
        assert!(matches!(
            result.expect("The download hangs"),
            Err(DownloadError::EventsEnded(_))
        ));
    }
}
