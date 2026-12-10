use slab::Slab;

use simploxide_sxcrt_sys::SimpleXChat;

use crate::{
    CallError, ChatCommand, CmdReceiver, DbOpts, DefaultUser, EventTransmitter, InitError,
    RawClient, RawEventQueue, ShutdownEmitter, SysCallError, SysInitError, WorkerConfig,
};

use std::{
    io,
    sync::{
        Arc, OnceLock,
        mpsc::{self, TryRecvError},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

const GLOBAL_THREAD_NAME: &str = "sxc-worker-global";
const POOL_THREAD_PREFIX: &str = "sxc-worker-";
const MAX_PREALLOCATED_INSTANCES: usize = 64;

type NewChatResponse = Result<(RawClient, RawEventQueue), InitError>;
type NewChatResponder = tokio::sync::oneshot::Sender<NewChatResponse>;

pub fn init(config: WorkerConfig) -> &'static Worker {
    static GLOBAL_WORKER: OnceLock<Worker> = OnceLock::new();

    GLOBAL_WORKER.get_or_init(move || {
        let (worker, _detached) = spawn_worker(config, GLOBAL_THREAD_NAME.to_owned())
            .expect("Failed to spawn the global worker thread");

        worker
    })
}

/// A cloneable handle to a dedicated worker thread created by [`WorkerPool::spawn`].
///
/// Chat instances created with [`WorkerHandle::init`] are pinned to the thread behind the handle
/// for their whole life. The thread keeps running for as long as any handle clone or any
/// [`RawClient`] created through it is alive.
#[derive(Clone)]
pub struct WorkerHandle(Worker);

impl WorkerHandle {
    /// Open a SimpleX database and start receiving events on the thread behind this handle.
    ///
    /// Works like [`crate::init_with_config`] except that the instance is served by the dedicated
    /// thread instead of the global one. Fails with [`InitError::InstanceLimit`] when the thread
    /// already serves [`WorkerConfig::max_instances`] chats.
    pub async fn init(
        &self,
        default_user: DefaultUser,
        db_opts: DbOpts,
    ) -> Result<(RawClient, RawEventQueue), InitError> {
        self.0.spawn_chat(default_user, db_opts).await
    }
}

/// An owner of dedicated worker threads.
///
/// Dropping the pool detaches its threads: they keep running until all their handles and clients
/// are gone. Use [`WorkerPool::join`] to wait for that explicitly.
#[derive(Default)]
pub struct WorkerPool {
    threads: Vec<JoinHandle<()>>,
}

impl WorkerPool {
    pub fn new() -> Self {
        Self::default()
    }

    /// Start a new dedicated worker thread with its own `config` and return a handle to it.
    ///
    /// The thread is named after [`WorkerConfig::name`] or, if it's not set, `sxc-worker-{n}` where
    /// `n` is the 1-based index of the thread in this pool.
    pub fn spawn(&mut self, config: WorkerConfig) -> io::Result<WorkerHandle> {
        let default_name = format!("{POOL_THREAD_PREFIX}{}", self.threads.len() + 1);
        let (worker, thread) = spawn_worker(config, default_name)?;

        self.threads.push(thread);
        Ok(WorkerHandle(worker))
    }

    /// Block until every thread of the pool exits and return their results in spawn order.
    ///
    /// A thread exits only after all its [`WorkerHandle`] clones and all [`RawClient`]s created
    /// through it are dropped, so this waits for the natural end of the threads and does not stop
    /// them. Drop or disconnect everything that uses the threads first, otherwise this call never
    /// returns. Wrap the call into `tokio::task::spawn_blocking` when calling from async code.
    pub fn join(self) -> Vec<thread::Result<()>> {
        self.threads.into_iter().map(JoinHandle::join).collect()
    }
}

#[derive(Clone)]
pub struct Worker(mpsc::Sender<WorkerCommand>);
type WorkerCtrl = mpsc::Receiver<WorkerCommand>;

impl Worker {
    pub async fn spawn_chat(
        &self,
        default_user: DefaultUser,
        db_opts: DbOpts,
    ) -> Result<(RawClient, RawEventQueue), InitError> {
        let (responder, response) = tokio::sync::oneshot::channel();

        self.0
            .send(WorkerCommand::NewChat(Box::new(NewChatParams {
                worker: self.clone(),
                default_user,
                db_opts,
                responder,
            })))
            .map_err(|_| InitError::WorkerDied)?;

        response.await.map_err(|_| InitError::WorkerDied)?
    }

    pub fn wake(&self) {
        let _ = self.0.send(WorkerCommand::Wakeup);
    }
}

struct WorkerThread {
    ctrl: WorkerCtrl,
    chats: Slab<Chat>,
    poll_order: RoundRobin<usize>,
    remove_queue: Vec<usize>,
    config: WorkerConfig,
    skipped_iterations: u8,
}

impl WorkerThread {
    fn spawn(
        ctrl: WorkerCtrl,
        mut config: WorkerConfig,
        default_name: String,
    ) -> io::Result<JoinHandle<()>> {
        let name = config.name.take().unwrap_or(default_name);

        thread::Builder::new().name(name).spawn(move || {
            let capacity = config.max_instances.min(MAX_PREALLOCATED_INSTANCES);

            WorkerThread {
                ctrl,
                chats: Slab::with_capacity(capacity),
                poll_order: RoundRobin::with_capacity(capacity),
                remove_queue: Vec::with_capacity(capacity),
                config,
                skipped_iterations: 0,
            }
            .run();
        })
    }

    fn run(mut self) {
        let mut has_activity = false;

        loop {
            if self.chats.is_empty() {
                // Blocking wait for new chat instance request. All senders being gone means that no
                // handle or client can reach this thread anymore.
                let Ok(cmd) = self.ctrl.recv() else {
                    return;
                };

                self.handle_ctrl_cmd(cmd);
                self.drain_ctrl();

                has_activity = true;
                continue;
            }

            // Need to update the order to correctly handle chat instance creations and removals
            // The call reuses the same allocation and is relativley cheap
            self.poll_order.set(self.chats.iter().map(|(k, _)| k));

            for chat_key in self.poll_order.iter().copied() {
                let status = self.chats[chat_key].handle_buffered_actions();
                has_activity |= status.not_skipped();

                if status.is_terminated() {
                    self.remove_queue.push(chat_key);
                }
            }

            for chat_key in self.remove_queue.drain(..) {
                let chat = self.chats.remove(chat_key);
                chat.close();
            }

            has_activity |= self.drain_ctrl();

            if has_activity {
                self.poll_order.advance();
                self.skipped_iterations = 0;
                has_activity = false;
            } else {
                const EXTRA_SPINS: u8 = 4;
                const SLEEP_STEP: u64 = 50;

                self.skipped_iterations = self.skipped_iterations.saturating_add(1);

                if self.skipped_iterations <= EXTRA_SPINS {
                    std::thread::yield_now();
                    continue;
                }

                let sleep_interval = std::cmp::min(
                    self.config.max_event_latency,
                    Duration::from_millis(
                        (self.skipped_iterations - EXTRA_SPINS) as u64 * SLEEP_STEP,
                    ),
                );

                if let Ok(cmd) = self.ctrl.recv_timeout(sleep_interval) {
                    self.handle_ctrl_cmd(cmd);
                    has_activity = true;
                }
            }
        }
    }

    /// Returns true if there were any ctrl commands
    ///
    /// Drain is needed to cleanup multiple wakeups at once
    fn drain_ctrl(&mut self) -> bool {
        let mut drained = false;
        while let Ok(cmd) = self.ctrl.try_recv() {
            drained = true;
            self.handle_ctrl_cmd(cmd);
        }

        drained
    }

    fn handle_ctrl_cmd(&mut self, cmd: WorkerCommand) {
        match cmd {
            WorkerCommand::NewChat(new_chat_params) => {
                self.spawn_chat(new_chat_params);
            }

            WorkerCommand::Wakeup => {}

            #[cfg(test)]
            WorkerCommand::Panic => panic!("induced by a test"),
        }
    }

    #[allow(clippy::boxed_local)]
    fn spawn_chat(&mut self, params: Box<NewChatParams>) {
        let responder = params.responder;

        if self.chats.len() >= self.config.max_instances {
            let _ = responder.send(Err(InitError::InstanceLimit));
            return;
        }

        let chat = match simplex_chat_init(params.default_user, params.db_opts) {
            Ok(chat) => chat,
            Err(e) => {
                let _ = responder.send(Err(e));
                return;
            }
        };

        let (cmd_tx, cmd_rx) = mpsc::channel();
        let (ev_tx, ev_rx) = tokio::sync::mpsc::unbounded_channel();
        let (shutdown_tx, shutdown_rx) = tokio::sync::watch::channel(false);

        let client = RawClient {
            tx: cmd_tx,
            worker: params.worker,
            shutdown: shutdown_rx,
        };

        let events = RawEventQueue { receiver: ev_rx };

        self.chats.insert(Chat {
            chat,
            cmd_rx,
            _panic_notice: PanicNotice(ev_tx.clone()),
            ev_tx,
            shutdown: shutdown_tx,
            error: None,
            max_cmds_per_iter: self.config.max_cmds_per_iter,
            max_events_per_iter: self.config.max_events_per_iter,
        });

        let _ = responder.send(Ok((client, events)));
    }
}

fn spawn_worker(
    config: WorkerConfig,
    default_name: String,
) -> io::Result<(Worker, JoinHandle<()>)> {
    // `thread::Builder::spawn` panics on such names instead of returning an error
    if config.name.as_ref().is_some_and(|name| name.contains('\0')) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "thread name contains a null byte",
        ));
    }

    let (cmd, ctrl) = mpsc::channel();
    let thread = WorkerThread::spawn(ctrl, config, default_name)?;

    Ok((Worker(cmd), thread))
}

struct Chat {
    chat: SimpleXChat,
    cmd_rx: CmdReceiver,
    ev_tx: EventTransmitter,
    shutdown: ShutdownEmitter,
    error: Option<Arc<CallError>>,
    max_cmds_per_iter: usize,
    max_events_per_iter: usize,
    _panic_notice: PanicNotice,
}

impl Chat {
    fn handle_buffered_actions(&mut self) -> Status {
        let mut status = Status::Skipped;

        for _ in 0..self.max_events_per_iter {
            match self.chat.try_recv_msg() {
                Ok(event) if event.is_empty() => break,
                Ok(event) => {
                    status = Status::Executed;
                    let _ = self.ev_tx.send(Ok(event));
                }
                Err(err) => {
                    let err = Arc::new(CallError::from(err));
                    self.error = Some(err.clone());
                    let _ = self.ev_tx.send(Err(err));

                    return Status::Terminated;
                }
            }
        }

        for _ in 0..self.max_cmds_per_iter {
            match self.cmd_rx.try_recv() {
                Ok(ChatCommand::Execute(cmd, responder)) => {
                    status = Status::Executed;
                    let output = self.chat.send_cmd(cmd);
                    let _ = responder.send(output.map_err(|e| Arc::new(e.into())));
                }
                Ok(ChatCommand::Disconnect) | Err(TryRecvError::Disconnected) => {
                    return Status::Terminated;
                }
                Err(TryRecvError::Empty) => {
                    break;
                }
            }
        }

        status
    }

    fn close(mut self) {
        let _ = self.chat.send_cmd("/_stop".to_owned());

        while let Ok(cmd) = self.cmd_rx.try_recv() {
            if let ChatCommand::Execute(_, responder) = cmd {
                let _ = responder.send(Err(self
                    .error
                    .clone()
                    .unwrap_or_else(|| Arc::new(CallError::Disconnected))));
            }
        }

        drop(self.cmd_rx);

        // Give the Haskell sometime to submit the last events
        //
        // TODO: investigate waiting for a "chatStopped" event instead. This would be a reliable
        // drain boundary, but it also extends the time the worker thread is unavailable to other
        // chat instances. Research perfomanc costs
        std::thread::yield_now();

        loop {
            match self.chat.try_recv_msg() {
                Ok(event) => {
                    if event.is_empty() {
                        break;
                    }

                    let _ = self.ev_tx.send(Ok(event));
                }
                Err(e) => {
                    let _ = self.ev_tx.send(Err(Arc::new(e.into())));
                    break;
                }
            }
        }

        // Calls chat_close_store in the destructor
        drop(self.chat);
        let _ = self.shutdown.send(true);
    }
}

/// A helper that ensures correct intialization of the underlying SimpleX runtime
fn simplex_chat_init(default_user: DefaultUser, db_opts: DbOpts) -> Result<SimpleXChat, InitError> {
    const MAX_DB_PREFIX_LEN: usize = 256;
    const MAX_DISPLAY_NAME_LEN: usize = 80;

    if db_opts.prefix.len() > MAX_DB_PREFIX_LEN
        || default_user.display_name.len() > MAX_DISPLAY_NAME_LEN
    {
        return Err(InitError::InputTooLong);
    }

    let mut chat = SimpleXChat::init(
        db_opts.prefix,
        db_opts.key.unwrap_or_default(),
        db_opts.migration,
    )?;

    let output = chat.send_cmd("/users".to_owned())?;

    // To start chat successfully SimpleX instance must have one existing user
    if output.contains("\"users\":[]") {
        let subject = if default_user.is_bot { "bot" } else { "user" };
        let output = chat.send_cmd(format!("/create {subject} '{}'", default_user.display_name))?;

        if !output.contains("activeUser") {
            let json = serde_json::from_str(&output).map_err(SysCallError::InvalidJson)?;
            return Err(SysInitError::DbError(json).into());
        }
    }

    let output = chat.send_cmd("/_start".to_owned())?;

    if !output.contains("chatStarted") {
        let json = serde_json::from_str(&output).map_err(SysCallError::InvalidJson)?;
        return Err(SysInitError::DbError(json).into());
    }

    Ok(chat)
}

// A separate type because `Chat::close` moves fields out of `Chat`, so `Chat` cannot impl `Drop`
struct PanicNotice(EventTransmitter);

impl Drop for PanicNotice {
    fn drop(&mut self) {
        if thread::panicking() {
            let _ = self.0.send(Err(Arc::new(CallError::WorkerDied)));
        }
    }
}

struct RoundRobin<T> {
    order: Vec<T>,
    pos: usize,
}

impl<T> RoundRobin<T> {
    fn with_capacity(cap: usize) -> Self {
        Self {
            order: Vec::with_capacity(cap),
            pos: 0,
        }
    }

    fn set(&mut self, new_order: impl IntoIterator<Item = T>) {
        self.order.clear();
        self.order.extend(new_order);
        self.pos = self.pos.checked_rem(self.order.len()).unwrap_or(0);
    }

    fn advance(&mut self) {
        self.pos = (self.pos + 1).checked_rem(self.order.len()).unwrap_or(0);
    }

    fn iter(&self) -> impl Iterator<Item = &T> {
        self.order[self.pos..].iter().chain(&self.order[..self.pos])
    }
}

enum WorkerCommand {
    NewChat(Box<NewChatParams>),
    // Interrupts the backoff sleep so a newly queued command is processed without waiting for the
    // next natural wake-up.
    //
    // TODO: Consider splitting into a separate ZST channel to optimize memory utilization
    Wakeup,
    #[cfg(test)]
    Panic,
}

struct NewChatParams {
    worker: Worker,
    db_opts: DbOpts,
    default_user: DefaultUser,
    responder: NewChatResponder,
}

#[derive(Clone, Copy)]
enum Status {
    Skipped,
    Executed,
    Terminated,
}

impl Status {
    fn is_terminated(self) -> bool {
        matches!(self, Self::Terminated)
    }

    fn not_skipped(self) -> bool {
        !matches!(self, Self::Skipped)
    }
}

#[cfg(test)]
mod tests {
    use super::WorkerCommand;
    use crate::{CallError, DbOpts, DefaultUser, InitError, WorkerConfig, WorkerPool};

    use std::time::Duration;

    #[tokio::test]
    async fn a_panicked_worker_is_reported_as_worker_died() {
        let dir = std::path::Path::new("./test_db/unit/panic");
        let _ = std::fs::remove_dir_all(dir);
        std::fs::create_dir_all(dir).unwrap();

        let mut pool = WorkerPool::new();
        let handle = pool.spawn(WorkerConfig::new()).unwrap();

        let (client, mut events) = handle
            .init(
                DefaultUser::bot("Doomed"),
                DbOpts::unencrypted(dir.join("db")),
            )
            .await
            .unwrap();

        assert!((handle.0).0.send(WorkerCommand::Panic).is_ok());

        let error = tokio::time::timeout(Duration::from_secs(10), async {
            loop {
                match events.next_event().await {
                    Some(Ok(_)) => {}
                    Some(Err(e)) => break e,
                    None => panic!("The event queue closed without an error"),
                }
            }
        })
        .await
        .unwrap();

        assert!(matches!(*error, CallError::WorkerDied));
        assert!(events.next_event().await.is_none());

        let error = client.send("/users".to_owned()).await.unwrap_err();
        assert!(matches!(*error, CallError::WorkerDied));

        let rejected = handle
            .init(
                DefaultUser::bot("Late"),
                DbOpts::unencrypted(dir.join("late")),
            )
            .await;
        assert!(matches!(rejected.err(), Some(InitError::WorkerDied)));

        client.disconnect().await;

        let results = pool.join();
        assert_eq!(results.len(), 1);
        assert!(results.into_iter().all(|result| result.is_err()));
    }
}
