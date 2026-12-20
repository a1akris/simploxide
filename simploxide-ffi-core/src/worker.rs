use crate::{
    CallError, ChatCommand, CmdReceiver, DbOpts, DefaultUser, InitError, RawClient, RawEventQueue,
    ShutdownEmitter, SysCallError, SysInitError, WorkerConfig,
    db::{self, DatabaseLease, DatabaseUser},
    events::{EventLink, Events, Failure},
};

use simploxide_sxcrt_sys::{CommandHandle, SimpleXChat};
use slab::Slab;

use std::{
    io,
    sync::{
        Arc, OnceLock, Weak,
        mpsc::{self, TryRecvError},
    },
    thread::{self, JoinHandle},
};

const GLOBAL_THREAD_NAME: &str = "sx-global";
const POOL_THREAD_PREFIX: &str = "sx-worker-";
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

/// A cloneable handle to a dedicated worker created by [`WorkerPool::spawn`].
///
/// Chat instances created with [`WorkerHandle::init`] are pinned to the worker behind the handle
/// for their whole life. The worker keeps running for as long as any handle clone or any
/// [`RawClient`] created through it is alive.
#[derive(Clone)]
pub struct WorkerHandle(Worker);

impl WorkerHandle {
    /// Open a SimpleX database and start receiving events on the worker behind this handle.
    ///
    /// Works like [`crate::init_with_config`] except that the instance is served by the dedicated
    /// worker instead of the global one. Fails with [`InitError::InstanceLimit`] when the worker
    /// already serves [`WorkerConfig::max_instances`] chats.
    pub async fn init(
        &self,
        default_user: DefaultUser,
        db_opts: DbOpts,
    ) -> Result<(RawClient, RawEventQueue), InitError> {
        self.0.spawn_chat(default_user, db_opts).await
    }
}

/// An owner of dedicated workers.
///
/// Dropping the pool detaches its workers: they keep running until all their handles and clients
/// are gone. Use [`WorkerPool::join`] to wait for that explicitly.
#[derive(Default)]
pub struct WorkerPool {
    threads: Vec<JoinHandle<()>>,
}

impl WorkerPool {
    pub fn new() -> Self {
        Self::default()
    }

    /// Start a new dedicated worker with its own `config` and return a handle to it.
    ///
    /// The worker is named after [`WorkerConfig::name`] or, if it's not set, `sx-worker-{n}` where
    /// `n` is the index of the worker in this pool.
    pub fn spawn(&mut self, config: WorkerConfig) -> io::Result<WorkerHandle> {
        let default_name = format!("{POOL_THREAD_PREFIX}{}", self.threads.len());
        let (worker, thread) = spawn_worker(config, default_name)?;

        self.threads.push(thread);
        Ok(WorkerHandle(worker))
    }

    /// Block until every worker of the pool exits and return their results in spawn order.
    ///
    /// A worker exits only after all its [`WorkerHandle`] clones and all [`RawClient`]s created
    /// through it are dropped, so this waits for the natural end of the workers and does not stop
    /// them. Drop all of these first, otherwise this call never returns. Clones of a disconnected
    /// client count too. Wrap the call into `tokio::task::spawn_blocking` when calling from async code.
    pub fn join(self) -> Vec<thread::Result<()>> {
        self.threads.into_iter().map(JoinHandle::join).collect()
    }
}

#[derive(Clone)]
pub struct Worker(mpsc::Sender<WorkerCommand>);
type WorkerCtrl = mpsc::Receiver<WorkerCommand>;

impl Worker {
    #[cfg(test)]
    pub fn detached() -> Self {
        Self(mpsc::channel().0)
    }

    pub async fn spawn_chat(
        &self,
        default_user: DefaultUser,
        db_opts: DbOpts,
    ) -> Result<(RawClient, RawEventQueue), InitError> {
        // `user` must live until the response arrives: the worker skips the request without it
        let (lease, user) = db::open(&db_opts.prefix).await?;
        let (responder, response) = tokio::sync::oneshot::channel();

        self.0
            .send(WorkerCommand::NewChat(Box::new(NewChatParams {
                worker: self.clone(),
                lease,
                user: Arc::downgrade(&user),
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

/// Wakes the command thread when a client is dropped, so that it notices a chat without clients.
/// Must be declared after the command transmitter: the channel has to disconnect first.
#[derive(Clone)]
pub struct ClientWaker(Worker);

impl ClientWaker {
    pub fn wake(&self) {
        self.0.wake();
    }
}

impl Drop for ClientWaker {
    fn drop(&mut self) {
        self.0.wake();
    }
}

struct WorkerThread {
    ctrl: WorkerCtrl,
    chats: Slab<Commands>,
    poll_order: RoundRobin<usize>,
    remove_queue: Vec<usize>,
    config: WorkerConfig,
    // Must be declared after `chats`: dropping it waits for the event thread, which has to own the
    // last handles of the chats
    events: EventLink,
}

impl WorkerThread {
    fn spawn(
        ctrl: WorkerCtrl,
        mut config: WorkerConfig,
        default_name: String,
    ) -> io::Result<JoinHandle<()>> {
        let name = config.name.take().unwrap_or(default_name);
        let events = EventLink::spawn(&config, format!("{name}-ev"))?;

        thread::Builder::new().name(name).spawn(move || {
            let capacity = config.max_instances.min(MAX_PREALLOCATED_INSTANCES);

            WorkerThread {
                ctrl,
                chats: Slab::with_capacity(capacity),
                poll_order: RoundRobin::with_capacity(capacity),
                remove_queue: Vec::with_capacity(capacity),
                config,
                events,
            }
            .run();

            simploxide_sxcrt_sys::thread_done();
        })
    }

    fn run(mut self) {
        loop {
            // Need to update the order to correctly handle chat instance creations and removals
            // The call reuses the same allocation and is relativley cheap
            self.poll_order.set(self.chats.iter().map(|(k, _)| k));

            let mut has_activity = false;

            for chat_key in self.poll_order.iter().copied() {
                let status = self.chats[chat_key].execute(&self.events);
                has_activity |= status.not_skipped();

                if status.is_terminated() {
                    self.remove_queue.push(chat_key);
                }
            }

            for chat_key in self.remove_queue.drain(..) {
                let chat = self.chats.remove(chat_key);
                chat.close(chat_key, &self.events);
            }

            has_activity |= self.drain_ctrl();

            if has_activity {
                self.poll_order.advance();
                continue;
            }

            // Every new command and dropped client sends a wake-up. All senders being gone means
            // that no handle or client can reach this thread anymore.
            let Ok(cmd) = self.ctrl.recv() else {
                return;
            };

            self.handle_ctrl_cmd(cmd);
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

            #[cfg(test)]
            WorkerCommand::PanicEventThread => self.events.panic(),
        }
    }

    #[allow(clippy::boxed_local)]
    fn spawn_chat(&mut self, params: Box<NewChatParams>) {
        if params.user.strong_count() == 0 {
            return;
        }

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

        let Some(database) = params.user.upgrade() else {
            return;
        };

        let (cmd_tx, cmd_rx) = mpsc::channel();
        let (ev_tx, ev_rx) = tokio::sync::mpsc::unbounded_channel();
        let (shutdown_tx, shutdown_rx) = tokio::sync::watch::channel(false);

        let client = RawClient {
            tx: cmd_tx,
            worker: ClientWaker(params.worker.clone()),
            shutdown: shutdown_rx,
            database,
        };

        let event_queue = RawEventQueue { receiver: ev_rx };

        let (command_handle, receive_handle) = chat.split();
        let lease = Arc::new(params.lease);
        let entry = self.chats.vacant_entry();

        let events = Events::new(
            entry.key(),
            receive_handle,
            Arc::clone(&lease),
            ev_tx,
            params.worker,
            self.config.max_events_per_iter,
        );

        entry.insert(Commands {
            handle: command_handle,
            lease,
            cmd_rx,
            shutdown: shutdown_tx,
            failure: events.failure(),
            max_cmds_per_iter: self.config.max_cmds_per_iter,
        });

        self.events.register(events);

        let _ = responder.send(Ok((client, event_queue)));
    }
}

struct Commands {
    handle: CommandHandle,
    // Must be declared after `handle`: the database is open for as long as any handle exists
    lease: Arc<DatabaseLease>,
    cmd_rx: CmdReceiver,
    shutdown: ShutdownEmitter,
    failure: Failure,
    max_cmds_per_iter: usize,
}

impl Commands {
    fn execute(&mut self, events: &EventLink) -> Status {
        if self.failure.get().is_some() {
            return Status::Terminated;
        }

        let mut status = Status::Skipped;

        for _ in 0..self.max_cmds_per_iter.max(1) {
            match self.cmd_rx.try_recv() {
                Ok(ChatCommand::Execute(cmd, responder)) => {
                    status = Status::Executed;
                    events.assert_alive();
                    let output = self.handle.send_cmd(cmd);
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

    /// Stops the chat, rejects the queued commands and leaves closing to the event thread.
    fn close(mut self, key: usize, events: &EventLink) {
        events.assert_alive();
        let _ = self.handle.send_cmd("/_stop".to_owned());

        while let Ok(cmd) = self.cmd_rx.try_recv() {
            if let ChatCommand::Execute(_, responder) = cmd {
                let _ = responder.send(Err(self
                    .failure
                    .get()
                    .cloned()
                    .unwrap_or_else(|| Arc::new(CallError::Disconnected))));
            }
        }

        drop(self.cmd_rx);
        drop(self.handle);
        drop(self.lease);
        events.retire(key, self.shutdown);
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
    // TODO: Consider splitting into a separate ZST channel to optimize memory utilization
    Wakeup,
    #[cfg(test)]
    Panic,
    #[cfg(test)]
    PanicEventThread,
}

struct NewChatParams {
    worker: Worker,
    lease: DatabaseLease,
    // Gone once the caller cancels the initialisation
    user: Weak<DatabaseUser>,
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

    #[tokio::test]
    async fn a_panicked_event_thread_takes_the_worker_down() {
        let dir = std::path::Path::new("./test_db/unit/event_panic");
        let _ = std::fs::remove_dir_all(dir);
        std::fs::create_dir_all(dir).unwrap();

        let mut pool = WorkerPool::new();
        let handle = pool.spawn(WorkerConfig::new()).unwrap();

        let (client, mut events) = handle
            .init(
                DefaultUser::bot("Deaf"),
                DbOpts::unencrypted(dir.join("db")),
            )
            .await
            .unwrap();

        assert!((handle.0).0.send(WorkerCommand::PanicEventThread).is_ok());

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

        let error = client.send("/users".to_owned()).await.unwrap_err();
        assert!(matches!(*error, CallError::WorkerDied));

        client.disconnect().await;
        drop(handle);

        let results = pool.join();
        assert!(results.into_iter().all(|result| result.is_err()));
    }
}
