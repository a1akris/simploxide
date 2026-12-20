//! Event thread implementation with fair round-robin events polling

use crate::{
    CallError, EventTransmitter, ShutdownEmitter, SysCallError, WorkerConfig, db::DatabaseLease,
    worker::Worker,
};
use simploxide_sxcrt_sys::ReceiveHandle;

use std::{
    io, panic,
    sync::{
        Arc, OnceLock,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, TryRecvError},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

const MIN_WAIT: Duration = Duration::from_millis(1);

/// The first error of the event side. Once set, the command side closes the chat.
pub type Failure = Arc<OnceLock<Arc<CallError>>>;

/// How long a visited chat may keep the event thread waiting for an event.
///
/// The only chat delays nobody, and an event ends the wait at once, so it always gets the longest
/// wait. Several chats delay each other, so their waits start short and grow only while all of them
/// are idle.
struct PollWait {
    round_budget: Duration,
    max_wait: Duration,
    backoff: Duration,
}

impl PollWait {
    fn new(round_budget: Duration, max_wait: Duration) -> Self {
        Self {
            round_budget,
            max_wait: max_wait.max(MIN_WAIT),
            backoff: MIN_WAIT,
        }
    }

    fn get(&self, chats: usize) -> Duration {
        let longest = self.longest(chats);

        if chats == 1 {
            longest
        } else {
            self.backoff.min(longest)
        }
    }

    /// Visiting every chat once must fit into the round budget
    fn longest(&self, chats: usize) -> Duration {
        let chats = u32::try_from(chats.max(1)).unwrap_or(u32::MAX);
        (self.round_budget / chats).clamp(MIN_WAIT, self.max_wait)
    }

    fn grow(&mut self) {
        self.backoff = self.backoff.saturating_mul(2).min(self.max_wait);
    }

    fn reset(&mut self) {
        self.backoff = MIN_WAIT;
    }
}

/// The command thread's side of its event thread.
///
/// Dropping it waits for the event thread to close the remaining chats and exit, so all command
/// handles must be dropped first.
pub struct EventLink {
    messages: Option<mpsc::Sender<EventCommand>>,
    thread: Option<JoinHandle<()>>,
    alive: Arc<AtomicBool>,
}

impl EventLink {
    pub fn spawn(config: &WorkerConfig, name: String) -> io::Result<Self> {
        let (tx, rx) = mpsc::channel();
        let alive = Arc::new(AtomicBool::new(true));

        let event_thread = EventThread {
            _alive: AliveFlag(Arc::clone(&alive)),
            messages: rx,
            chats: Vec::new(),
            poll_wait: PollWait::new(config.max_event_latency, config.max_poll_wait),
        };

        let thread = thread::Builder::new().name(name).spawn(move || {
            event_thread.run();
            simploxide_sxcrt_sys::thread_done();
        })?;

        Ok(Self {
            messages: Some(tx),
            thread: Some(thread),
            alive,
        })
    }

    /// A command can block forever without a receiver, so no command may run after the event thread
    /// is gone.
    pub fn assert_alive(&self) {
        assert!(
            self.alive.load(Ordering::Acquire),
            "The event thread panicked"
        );
    }

    pub fn register(&self, events: Events) {
        self.send(EventCommand::Register(Box::new(events)));
    }

    #[cfg(test)]
    pub fn panic(&self) {
        self.send(EventCommand::Panic);
    }

    /// The command handle of the chat must be dropped before this call.
    pub fn retire(&self, key: usize, shutdown: ShutdownEmitter) {
        self.send(EventCommand::Retire { key, shutdown });
    }

    fn send(&self, message: EventCommand) {
        let sent = self
            .messages
            .as_ref()
            .is_some_and(|messages| messages.send(message).is_ok());

        assert!(sent, "The event thread panicked");
    }
}

impl Drop for EventLink {
    fn drop(&mut self) {
        drop(self.messages.take());

        if let Some(thread) = self.thread.take()
            && let Err(payload) = thread.join()
            && !thread::panicking()
        {
            panic::resume_unwind(payload);
        }
    }
}

/// The receiving half of a chat, created by the command thread and owned by the event thread.
pub struct Events {
    key: usize,
    handle: ReceiveHandle,
    // Must be declared after `handle`: the database is open for as long as any handle exists
    lease: Arc<DatabaseLease>,
    ev_tx: EventTransmitter,
    failure: Failure,
    command_thread: Worker,
    max_events_per_iter: usize,
    _panic_notice: PanicNotice,
}

impl Events {
    pub fn new(
        key: usize,
        handle: ReceiveHandle,
        lease: Arc<DatabaseLease>,
        ev_tx: EventTransmitter,
        command_thread: Worker,
        max_events_per_iter: usize,
    ) -> Self {
        Self {
            key,
            handle,
            lease,
            _panic_notice: PanicNotice(ev_tx.clone()),
            ev_tx,
            failure: Failure::default(),
            command_thread,
            max_events_per_iter,
        }
    }

    pub fn failure(&self) -> Failure {
        Arc::clone(&self.failure)
    }

    /// Waits for the first event only and forwards at least that one. Returns false if there was none
    fn receive(&mut self, wait: Duration) -> bool {
        if !self.forward_next(wait) {
            return false;
        }

        for _ in 1..self.max_events_per_iter {
            if !self.forward_next(MIN_WAIT) {
                break;
            }
        }

        true
    }

    fn drain(&mut self) {
        while self.forward_next(MIN_WAIT) {}
    }

    /// Returns false if there was no event to forward
    fn forward_next(&mut self, wait: Duration) -> bool {
        match self.handle.recv_msg_wait(wait) {
            Ok(event) if event.is_empty() => false,
            Ok(event) => {
                let _ = self.ev_tx.send(Ok(event));
                true
            }
            Err(error) => {
                self.fail(error);
                false
            }
        }
    }

    // Receiving continues after a failure because commands can still be running
    fn fail(&self, error: SysCallError) {
        let error = Arc::new(CallError::from(error));

        if self.failure.set(Arc::clone(&error)).is_ok() {
            let _ = self.ev_tx.send(Err(error));
            self.command_thread.wake();
        }
    }

    fn close(mut self, shutdown: ShutdownEmitter) {
        self.drain();
        // The command handle is gone, so this stops the chat and closes its database
        drop(self.handle);
        drop(self.lease);
        let _ = shutdown.send(true);
    }

    fn abandon(mut self) {
        self.drain();
        let _ = self.ev_tx.send(Err(Arc::new(CallError::WorkerDied)));
    }
}

struct PanicNotice(EventTransmitter);

impl Drop for PanicNotice {
    fn drop(&mut self) {
        if thread::panicking() {
            let _ = self.0.send(Err(Arc::new(CallError::WorkerDied)));
        }
    }
}

enum EventCommand {
    Register(Box<Events>),
    Retire {
        key: usize,
        shutdown: ShutdownEmitter,
    },
    #[cfg(test)]
    Panic,
}

struct CommandThreadGone;

struct AliveFlag(Arc<AtomicBool>);

impl Drop for AliveFlag {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

struct EventThread {
    // Must be the first field: a panic has to clear the flag before any receive handle is dropped
    _alive: AliveFlag,
    messages: mpsc::Receiver<EventCommand>,
    chats: Vec<Events>,
    poll_wait: PollWait,
}

impl EventThread {
    fn run(mut self) {
        loop {
            if self.chats.is_empty() {
                let Ok(message) = self.messages.recv() else {
                    return;
                };

                self.handle_message(message);
            }

            let Ok(received) = self.visit_chats() else {
                // A regular exit of the command thread retires every chat first, so the remaining
                // ones belong to a panicked thread
                self.chats.drain(..).for_each(Events::abandon);
                return;
            };

            if received {
                self.poll_wait.reset();
            } else {
                self.poll_wait.grow();
            }
        }
    }

    /// Returns true if any chat had events
    fn visit_chats(&mut self) -> Result<bool, CommandThreadGone> {
        let chats = self.chats.len();
        let wait = self.poll_wait.get(chats);
        let mut received = false;

        // The chats registered meanwhile belong to the next round: `wait` doesn't count them
        for index in 0..chats {
            // Not once per round, otherwise closing a chat waits for all the others
            self.handle_messages()?;

            let Some(chat) = self.chats.get_mut(index) else {
                break;
            };

            received |= chat.receive(wait);
        }

        Ok(received)
    }

    fn handle_messages(&mut self) -> Result<(), CommandThreadGone> {
        loop {
            match self.messages.try_recv() {
                Ok(message) => self.handle_message(message),
                Err(TryRecvError::Empty) => return Ok(()),
                Err(TryRecvError::Disconnected) => return Err(CommandThreadGone),
            }
        }
    }

    fn handle_message(&mut self, message: EventCommand) {
        match message {
            EventCommand::Register(events) => self.chats.push(*events),
            EventCommand::Retire { key, shutdown } => {
                if let Some(index) = self.chats.iter().position(|chat| chat.key == key) {
                    self.chats.remove(index).close(shutdown);
                }
            }
            #[cfg(test)]
            EventCommand::Panic => panic!("induced by a test"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Events, MIN_WAIT, PollWait};
    use crate::{
        CallError, EventReceiver, MigrationConfirmation, SysCallError, db, worker::Worker,
    };
    use simploxide_sxcrt_sys::{CommandHandle, QueueSize, SimpleXChat};

    use std::{
        num::NonZeroU16,
        sync::{Arc, mpsc},
        thread,
        time::Duration,
    };

    const ROUND_BUDGET: Duration = Duration::from_millis(1000);
    const MAX_WAIT: Duration = Duration::from_millis(100);
    const QUEUE_SIZE: u16 = 4;

    fn idle_waits(wait: &mut PollWait, chats: usize, rounds: usize) -> Vec<u128> {
        (0..rounds)
            .map(|_| {
                let current = wait.get(chats);
                wait.grow();
                current.as_millis()
            })
            .collect()
    }

    #[test]
    fn a_single_chat_gets_the_maximum_wait_from_the_start() {
        let mut wait = PollWait::new(ROUND_BUDGET, MAX_WAIT);
        assert_eq!(wait.get(1), MAX_WAIT);

        wait.reset();
        assert_eq!(wait.get(1), MAX_WAIT);
    }

    #[test]
    fn a_round_budget_below_the_maximum_wait_limits_a_single_chat() {
        let budget = MAX_WAIT / 2;
        assert_eq!(PollWait::new(budget, MAX_WAIT).get(1), budget);
    }

    #[test]
    fn waits_of_several_chats_double_up_to_the_maximum_wait() {
        let mut wait = PollWait::new(ROUND_BUDGET, MAX_WAIT);
        assert_eq!(
            idle_waits(&mut wait, 2, 9),
            [1, 2, 4, 8, 16, 32, 64, 100, 100]
        );
    }

    #[test]
    fn waits_of_many_chats_double_up_to_their_share_of_the_round_budget() {
        let mut wait = PollWait::new(ROUND_BUDGET, MAX_WAIT);
        assert_eq!(idle_waits(&mut wait, 20, 8), [1, 2, 4, 8, 16, 32, 50, 50]);
    }

    #[test]
    fn a_reset_makes_the_waits_of_several_chats_short_again() {
        let mut wait = PollWait::new(ROUND_BUDGET, MAX_WAIT);
        idle_waits(&mut wait, 2, 9);

        wait.reset();
        assert_eq!(wait.get(2), MIN_WAIT);
    }

    #[test]
    fn no_configuration_makes_waits_shorter_than_the_minimum() {
        assert_eq!(
            PollWait::new(ROUND_BUDGET, MAX_WAIT).longest(5000),
            MIN_WAIT
        );
        assert_eq!(PollWait::new(Duration::ZERO, MAX_WAIT).longest(1), MIN_WAIT);
        assert_eq!(
            PollWait::new(ROUND_BUDGET, Duration::ZERO).longest(1),
            MIN_WAIT
        );
    }

    /// A chat with an empty event queue of `QUEUE_SIZE`
    async fn open_chat(test: &str) -> (CommandHandle, Events, EventReceiver) {
        let dir = format!("./test_db/unit/{test}");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let prefix = format!("{dir}/db");

        let (lease, _user) = db::open(&prefix).await.unwrap();
        let mut chat = SimpleXChat::init_with_queue_size(
            prefix,
            String::new(),
            MigrationConfirmation::YesUp,
            QueueSize(NonZeroU16::new(QUEUE_SIZE).unwrap()),
        )
        .unwrap();
        chat.send_cmd("/create user Test".to_owned()).unwrap();
        while !chat.try_recv_msg().unwrap().is_empty() {}

        let (commands, handle) = chat.split();
        let (ev_tx, ev_rx) = tokio::sync::mpsc::unbounded_channel();
        let events = Events::new(0, handle, Arc::new(lease), ev_tx, Worker::detached(), 1);

        (commands, events, ev_rx)
    }

    fn emit_event(commands: &mut CommandHandle) {
        let output = commands
            .send_cmd(r#"/debug event {"type":"chatSuspended"}"#.to_owned())
            .unwrap();
        assert!(output.contains("cmdOk"), "{output}");
    }

    #[tokio::test]
    async fn receiving_unblocks_a_command_on_a_full_event_queue() {
        let (mut commands, mut events, _received) = open_chat("full_queue").await;

        for _ in 0..QUEUE_SIZE {
            emit_event(&mut commands);
        }

        let (done, blocked_command) = mpsc::channel();
        thread::spawn(move || {
            emit_event(&mut commands);
            done.send(()).unwrap();
        });
        assert!(
            blocked_command
                .recv_timeout(Duration::from_millis(500))
                .is_err()
        );

        assert!(events.receive(MIN_WAIT));
        blocked_command
            .recv_timeout(Duration::from_secs(10))
            .expect("The blocked command must complete");
    }

    #[tokio::test]
    async fn only_the_first_failure_is_forwarded() {
        let (_commands, events, mut received) = open_chat("failure").await;

        events.fail(SysCallError::Failure);
        events.fail(SysCallError::Failure);

        let error = received.try_recv().unwrap().unwrap_err();
        assert!(matches!(*error, CallError::Sys(SysCallError::Failure)));
        assert!(received.try_recv().is_err());
    }
}
