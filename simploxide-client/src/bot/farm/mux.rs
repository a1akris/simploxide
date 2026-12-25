//! Commands multiplexer
//!
//! Most commands run as the active user, so the multiplexer switches it between the senders. It
//! runs one command at a time and gives the senders turns: the commands of one turn share a user
//! switch

use simploxide_api_types::{client_api::ClientApi, commands::ApiSetActiveUser};

use std::{
    collections::{HashMap, VecDeque, hash_map::Entry},
    time::{Duration, Instant},
};

use super::{DelegateReceiver, DelegateRequest, RequiredUser, farm_user_deletion};
use crate::id::UserId;

/// About the cost of four user switches. A turn ends once it has taken this long
const MAX_TURN: Duration = Duration::from_millis(10);

/// How long a turn waits for the sender's next command. A bot that awaits each response has nothing
/// queued when its command finishes, and waiting is much cheaper than switching back to it
const FOLLOW_UP_WAIT: Duration = Duration::from_micros(200);

/// The user that no command may delete
pub struct ProtectedUser {
    id: UserId,
    name: String,
}

impl ProtectedUser {
    pub fn new(id: UserId, name: String) -> Self {
        Self { id, name }
    }

    fn is_deleted_by(&self, cmd: &str) -> bool {
        // TODO: generate command parsers in simploxide-bindgen
        if let Some(args) = cmd.strip_prefix("/_delete user ") {
            args.split(' ').next().and_then(|id| id.parse().ok()) == Some(self.id.raw())
        } else if let Some(args) = cmd.strip_prefix("/delete user ") {
            let name = match args.strip_prefix('\'') {
                Some(quoted) => quoted.split('\'').next(),
                None => args.split([' ', ',']).next(),
            };

            name == Some(self.name.as_str())
        } else {
            false
        }
    }
}

pub fn start<C: 'static + Send + ClientApi>(
    client: C,
    requests: DelegateReceiver<C>,
    farm: ProtectedUser,
) where
    C::Error: 'static + Send,
{
    tokio::spawn(Box::pin(task(client, requests, farm)));
}

async fn task<C: ClientApi>(client: C, mut requests: DelegateReceiver<C>, farm: ProtectedUser) {
    let mut scheduler = Scheduler::new();
    // `None` when unknown
    let mut active_user = None;

    loop {
        let Some(sender) = scheduler.turns.pop_front() else {
            match requests.recv().await {
                Some(request) => scheduler.push(request),
                None => break,
            }

            scheduler.receive(&mut requests);
            continue;
        };

        let turn_start = Instant::now();

        while let Some(request) = scheduler.pop(sender) {
            if farm.is_deleted_by(&request.cmd) {
                let _ = request
                    .responder
                    .send(Err(farm_user_deletion(farm.id).into()));
                continue;
            }

            exec_request(&client, &mut active_user, request).await;
            scheduler.receive(&mut requests);

            if turn_start.elapsed() >= MAX_TURN {
                break;
            }

            scheduler.await_follow_up(sender, &mut requests).await;
        }

        scheduler.end_turn(sender);
    }
}

async fn exec_request<C: ClientApi>(
    client: &C,
    active_user: &mut Option<UserId>,
    request: DelegateRequest<C>,
) {
    if let RequiredUser::Sender = request.user
        && *active_user != Some(request.sender)
    {
        let switch = ApiSetActiveUser::new(request.sender.raw());

        if let Err(e) = client.api_set_active_user(switch).await {
            *active_user = None;
            let _ = request.responder.send(Err(e));
            return;
        }

        *active_user = Some(request.sender);
    }

    let result = client.send_raw(request.cmd).await;

    if request.changes_active_user {
        *active_user = None;
    }

    let _ = request.responder.send(result);
}

struct Scheduler<C: ClientApi> {
    /// Only senders with queued requests or with the current turn have an entry
    queues: HashMap<UserId, VecDeque<DelegateRequest<C>>>,
    /// Senders waiting for their turn. Each is listed once
    turns: VecDeque<UserId>,
}

impl<C: ClientApi> Scheduler<C> {
    fn new() -> Self {
        Self {
            queues: HashMap::new(),
            turns: VecDeque::new(),
        }
    }

    fn push(&mut self, request: DelegateRequest<C>) {
        match self.queues.entry(request.sender) {
            Entry::Occupied(mut queue) => queue.get_mut().push_back(request),
            Entry::Vacant(vacant) => {
                self.turns.push_back(request.sender);
                vacant.insert(VecDeque::new()).push_back(request);
            }
        }
    }

    /// Queue everything that was already sent without waiting for more
    fn receive(&mut self, requests: &mut DelegateReceiver<C>) {
        while let Ok(request) = requests.try_recv() {
            self.push(request);
        }
    }

    fn pop(&mut self, sender: UserId) -> Option<DelegateRequest<C>> {
        self.queues.get_mut(&sender)?.pop_front()
    }

    fn has_queued(&self, sender: UserId) -> bool {
        self.queues
            .get(&sender)
            .is_some_and(|queue| !queue.is_empty())
    }

    /// Give the current `sender` a chance to send its next command before the others get a turn
    async fn await_follow_up(&mut self, sender: UserId, requests: &mut DelegateReceiver<C>) {
        if self.turns.is_empty() {
            return;
        }

        let wait_start = Instant::now();

        // Tokio timers are too coarse for this wait. Yielding also lets the sender's task run on a
        // single-threaded runtime
        while !self.has_queued(sender) && wait_start.elapsed() < FOLLOW_UP_WAIT {
            tokio::task::yield_now().await;
            self.receive(requests);
        }
    }

    fn end_turn(&mut self, sender: UserId) {
        if self.has_queued(sender) {
            self.turns.push_back(sender);
        } else {
            self.queues.remove(&sender);
        }
    }
}

#[cfg(test)]
mod tests {
    use futures::{FutureExt as _, future::join_all};
    use simploxide_api_types::{
        NewUser,
        client_api::{BadResponseError, ClientApiError, FfiResponseShape},
        commands::{ApiDeleteUser, ReceiveFile},
    };

    use std::{
        collections::HashSet,
        sync::{Arc, Mutex},
    };

    use super::*;
    use crate::bot::farm::DelegateClient;

    const FARM: i64 = 1;
    const FARM_NAME: &str = "Farm";
    const ALICE: i64 = 2;
    const BOB: i64 = 3;
    const CAROL: i64 = 4;
    const CREATED: i64 = 100;

    /// How long commands starting with "busy" and "slow" block the backend
    const BUSY: Duration = Duration::from_micros(100);
    const SLOW: Duration = Duration::from_millis(15);

    #[derive(Debug)]
    struct MockError;

    impl std::fmt::Display for MockError {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("mock error")
        }
    }

    impl std::error::Error for MockError {}

    impl From<BadResponseError> for MockError {
        fn from(_: BadResponseError) -> Self {
            Self
        }
    }

    impl ClientApiError for MockError {
        fn bad_response(&self) -> Option<&BadResponseError> {
            None
        }

        fn bad_response_mut(&mut self) -> Option<&mut BadResponseError> {
            None
        }
    }

    #[derive(Default)]
    struct State {
        active_user: Option<i64>,
        switches: usize,
        /// Switching to these users fails and leaves another user active
        broken_users: HashSet<i64>,
        /// The active user and the command, for every command but the switches of the multiplexer
        log: Vec<(Option<i64>, String)>,
    }

    /// A serial SimpleX instance
    #[derive(Clone, Default)]
    struct Backend(Arc<Mutex<State>>);

    impl Backend {
        fn switches(&self) -> usize {
            self.0.lock().unwrap().switches
        }

        fn log(&self) -> Vec<(Option<i64>, String)> {
            self.0.lock().unwrap().log.clone()
        }

        fn commands(&self) -> Vec<String> {
            self.log().into_iter().map(|(_, cmd)| cmd).collect()
        }

        fn active_user_of(&self, command: &str) -> Option<i64> {
            let log = self.log();
            log.iter().find(|(_, cmd)| cmd == command).unwrap().0
        }
    }

    impl ClientApi for Backend {
        type ResponseShape<'de, T: 'de + serde::Deserialize<'de>> = FfiResponseShape<T>;
        type Error = MockError;

        async fn send_raw(&self, cmd: String) -> Result<String, Self::Error> {
            let mut state = self.0.lock().unwrap();

            if let Some(id) = cmd.strip_prefix("/_user ") {
                let id = id.parse().unwrap();
                state.switches += 1;

                if state.broken_users.contains(&id) {
                    state.active_user = None;
                    return Err(MockError);
                }

                state.active_user = Some(id);
                return Ok(active_user_response(id));
            }

            if cmd.starts_with("busy") {
                std::thread::sleep(BUSY);
            } else if cmd.starts_with("slow") {
                std::thread::sleep(SLOW);
            }

            let active_user = state.active_user;
            state.log.push((active_user, cmd.clone()));

            if cmd.starts_with("/_create user ") {
                state.active_user = Some(CREATED);
            } else if cmd.starts_with("/_delete user ") {
                state.active_user = None;
            }

            Ok(String::new())
        }
    }

    fn active_user_response(id: i64) -> String {
        let allow = serde_json::json!({ "allow": "no" });

        serde_json::json!({ "result": { "type": "activeUser", "user": {
            "userId": id,
            "agentUserId": id,
            "userContactId": id,
            "localDisplayName": "user",
            "profile": { "profileId": id, "displayName": "user", "fullName": "", "localAlias": "" },
            "fullPreferences": {
                "timedMessages": allow, "fullDelete": allow, "reactions": allow, "voice": allow,
                "files": allow, "calls": allow, "sessions": allow, "commands": []
            },
            "activeOrder": 1
        }}})
        .to_string()
    }

    /// A wrapper that forwards no typed method, as a user's or the library's own wrapper may do
    struct Wrapper(DelegateClient<Backend>);

    impl ClientApi for Wrapper {
        type ResponseShape<'de, T: 'de + serde::Deserialize<'de>> = FfiResponseShape<T>;
        type Error = MockError;

        fn send_raw(&self, cmd: String) -> impl Future<Output = Result<String, MockError>> + Send {
            self.0.send_raw(cmd)
        }
    }

    fn farm_user() -> ProtectedUser {
        ProtectedUser::new(UserId::from_raw(FARM), FARM_NAME.to_owned())
    }

    fn farm() -> (Backend, DelegateClient<Backend>) {
        let backend = Backend::default();
        let (client, requests) = DelegateClient::new(UserId::from_raw(FARM));
        start(backend.clone(), requests, farm_user());

        (backend, client)
    }

    fn bot(farm: &DelegateClient<Backend>, id: i64) -> DelegateClient<Backend> {
        farm.delegate_to(UserId::from_raw(id))
    }

    async fn send_all(client: &DelegateClient<Backend>, commands: impl Iterator<Item = String>) {
        join_all(commands.map(|cmd| client.send_raw(cmd))).await;
    }

    #[tokio::test]
    async fn commands_of_one_bot_stay_in_order_with_any_user_commands_mixed_in() {
        const COMMANDS: usize = 100;
        const ANY_USER_EVERY: usize = 10;

        let (backend, farm) = farm();
        let command = |id, n| match n % ANY_USER_EVERY {
            0 => format!("/freceive {id} {n}"),
            _ => format!("cmd {id} {n}"),
        };

        join_all([ALICE, BOB, CAROL].map(async |id| {
            send_all(&bot(&farm, id), (0..COMMANDS).map(|n| command(id, n))).await
        }))
        .await;

        for id in [ALICE, BOB, CAROL] {
            let executed: Vec<usize> = backend
                .commands()
                .iter()
                .filter_map(|cmd| {
                    let mut words = cmd.split(' ').skip(1);
                    (words.next() == Some(&id.to_string()))
                        .then(|| words.next().unwrap().parse().unwrap())
                })
                .collect();

            assert_eq!(executed, (0..COMMANDS).collect::<Vec<_>>());
        }
    }

    #[tokio::test]
    async fn a_command_runs_as_its_bot_after_the_bot_created_a_user() {
        let (backend, farm) = farm();
        let alice = Wrapper(bot(&farm, ALICE));

        let new_user = NewUser {
            profile: None,
            past_timestamp: false,
            user_chat_relay: false,
            client_service: false,
            undocumented: Default::default(),
        };
        let _ = alice.create_active_user(new_user).await;
        let _ = alice.send_raw("after".to_owned()).await;

        assert_eq!(backend.active_user_of("after"), Some(ALICE));
    }

    #[tokio::test]
    async fn a_command_runs_as_its_bot_after_the_bot_switched_the_user() {
        let (backend, farm) = farm();
        let alice = Wrapper(bot(&farm, ALICE));

        let _ = alice.api_set_active_user(ApiSetActiveUser::new(BOB)).await;
        let _ = alice.send_raw("after".to_owned()).await;

        assert_eq!(backend.active_user_of("after"), Some(ALICE));
    }

    #[tokio::test]
    async fn a_command_runs_as_its_bot_after_the_bot_deleted_a_user() {
        let (backend, farm) = farm();
        let alice = Wrapper(bot(&farm, ALICE));

        let delete = ApiDeleteUser {
            user_id: BOB,
            del_smp_queues: true,
            view_pwd: None,
        };
        let _ = alice.api_delete_user(delete).await;
        let _ = alice.send_raw("after".to_owned()).await;

        assert_eq!(backend.active_user_of("after"), Some(ALICE));
    }

    #[tokio::test]
    async fn a_command_runs_as_its_bot_after_a_failed_switch() {
        let (backend, farm) = farm();
        backend.0.lock().unwrap().broken_users.insert(BOB);
        let alice = bot(&farm, ALICE);

        let _ = alice.send_raw("before".to_owned()).await;
        assert!(bot(&farm, BOB).send_raw("bob".to_owned()).await.is_err());
        let _ = alice.send_raw("after".to_owned()).await;

        assert_eq!(backend.commands(), ["before", "after"]);
        assert_eq!(backend.active_user_of("after"), Some(ALICE));
    }

    #[tokio::test]
    async fn commands_for_any_user_cause_no_switch() {
        let (backend, farm) = farm();
        let alice = Wrapper(bot(&farm, ALICE));

        let _ = alice.list_users().await;
        let _ = alice.receive_file(ReceiveFile::new(1)).await;

        assert_eq!(backend.switches(), 0);
    }

    #[tokio::test]
    async fn a_bot_cannot_delete_the_farm_user() {
        let (backend, farm) = farm();
        let alice = bot(&farm, ALICE);

        for cmd in [
            format!("/_delete user {FARM} del_smp=on"),
            format!("/delete user {FARM_NAME}"),
            format!("/delete user '{FARM_NAME}'"),
        ] {
            assert!(alice.send_raw(cmd).await.is_err());
        }

        assert!(backend.commands().is_empty());
    }

    #[tokio::test]
    async fn a_file_is_cancelled_as_its_bot() {
        let (backend, farm) = farm();
        let _ = bot(&farm, BOB).send_raw("bob".to_owned()).await;

        let _ = Wrapper(bot(&farm, ALICE)).cancel_file(1).await;

        assert_eq!(backend.active_user_of("/fcancel 1"), Some(ALICE));
    }

    #[tokio::test]
    async fn bots_that_await_each_command_share_turns() {
        const BOTS: i64 = 12;
        const COMMANDS: usize = 50;
        const MAX_SWITCHES: usize = BOTS as usize * COMMANDS / 5;

        let (backend, farm) = farm();

        join_all((ALICE..ALICE + BOTS).map(|id| {
            let client = bot(&farm, id);
            tokio::spawn(async move {
                for _ in 0..COMMANDS {
                    client.send_raw("cmd".to_owned()).await.unwrap();
                }
            })
        }))
        .await;

        assert!(backend.switches() <= MAX_SWITCHES, "{}", backend.switches());
    }

    #[tokio::test]
    async fn a_busy_bot_delays_another_bot_by_at_most_one_turn() {
        const QUEUED: usize = 1000;
        const COMMANDS_PER_TURN: usize = (MAX_TURN.as_micros() / BUSY.as_micros()) as usize;

        let (backend, farm) = farm();
        let (alice, bob) = (bot(&farm, ALICE), bot(&farm, BOB));

        tokio::join!(
            send_all(&alice, (0..QUEUED).map(|_| "busy".to_owned())),
            bob.send_raw("bob".to_owned()).map(drop),
        );

        let position = backend.commands().iter().position(|cmd| cmd == "bob");
        assert!(position.unwrap() <= COMMANDS_PER_TURN, "{position:?}");
    }

    #[tokio::test]
    async fn bots_with_slow_commands_run_one_command_per_turn() {
        let (backend, farm) = farm();

        join_all(
            [ALICE, BOB, CAROL].map(async |id| {
                send_all(&bot(&farm, id), (0..2).map(|_| format!("slow {id}"))).await
            }),
        )
        .await;

        let expected = [ALICE, BOB, CAROL, ALICE, BOB, CAROL].map(|id| format!("slow {id}"));
        assert_eq!(backend.commands(), expected);
    }

    #[tokio::test]
    async fn a_single_busy_bot_causes_one_switch() {
        const COMMANDS_OF_SEVERAL_TURNS: usize = 300;

        let (backend, farm) = farm();

        send_all(
            &bot(&farm, ALICE),
            (0..COMMANDS_OF_SEVERAL_TURNS).map(|_| "busy".to_owned()),
        )
        .await;

        assert_eq!(backend.switches(), 1);
    }

    #[tokio::test]
    async fn queued_commands_finish_after_all_clients_are_dropped() {
        const DEADLINE: Duration = Duration::from_secs(5);

        let backend = Backend::default();
        let (farm, requests) = DelegateClient::new(UserId::from_raw(FARM));
        let multiplexer = tokio::spawn(task(backend.clone(), requests, farm_user()));

        for id in [ALICE, BOB] {
            // The first poll sends the command
            assert!(
                bot(&farm, id)
                    .send_raw(format!("cmd {id}"))
                    .now_or_never()
                    .is_none()
            );
        }
        drop(farm);

        tokio::time::timeout(DEADLINE, multiplexer)
            .await
            .unwrap()
            .unwrap();

        assert_eq!(
            backend.commands(),
            [ALICE, BOB].map(|id| format!("cmd {id}"))
        );
    }
}
