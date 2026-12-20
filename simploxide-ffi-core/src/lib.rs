//! A fully asynchrouns raw SimpleX client backed by the SimpleX FFI bindings(see
//! [simploxide_sxcrt_sys] for setup instructions) that provides:
//!
//! 1. Multi-instance support: run many SimpleX-Chat instances from a single process. Each instance
//!    is fully isolated. [`init`] and [`init_with_config`] create a single global worker on
//!    the first call and manage it implicitly: all instances created through these functions are
//!    served by that worker with fair round-robin scheduling and per-instance execution caps to
//!    prevent starvation. A worker is a pair of OS threads: one executes commands and the
//!    other receives events, so slow commands don't delay events. To manage worker threads explicitly(e.g. to
//!    isolate heavy instances from each other) use a [`WorkerPool`] and [`WorkerHandle::init`]. The global worker
//!    is never created if you stick to the [`WorkerPool`] and never reach to the [`init`] and [`init_with_config`] functions.
//!
//! 2. Complete asynchonisity: futures created by the same instance of a client are fully
//!    independent from each other. The event queue receives events independently from client
//!    actions.
//!
//! 3. Graceful shutdown with strong guarantees:
//!     - All commands enqueued before [`RawClient::disconnect`] are guaranteed to execute and
//!       return their responses.
//!
//!     - All commands enqueued after [`RawClient::disconnect`] are guaranteed to return
//!       [`CallError::Disconnected`] without being executed.
//!
//!     - You will receive events for as long as the chat instance is active. After disconnect the
//!       remaining buffered events are delivered and then the event queue closes.
//!
//! -----
//!
//! _Current implementation heavily depends on `tokio` runtime and won't work with other
//! executors._

mod db;
mod events;
mod worker;

pub use simploxide_core::SimplexVersion;
pub use simploxide_sxcrt_sys::{
    CallError as SysCallError, InitError as SysInitError, MigrationConfirmation,
};

use serde::Deserialize;

use simploxide_core::VersionInfo;

pub use worker::{WorkerHandle, WorkerPool};

use std::{path::Path, sync::Arc, time::Duration};

pub type Command = String;
pub type Event = String;
pub type Response = String;

pub type Result<T = (), E = Arc<CallError>> = ::std::result::Result<T, E>;

type FfiResponder = tokio::sync::oneshot::Sender<Result<Response>>;

type CmdTransmitter = std::sync::mpsc::Sender<ChatCommand>;
type CmdReceiver = std::sync::mpsc::Receiver<ChatCommand>;

type EventTransmitter = tokio::sync::mpsc::UnboundedSender<Result<Event>>;
pub type EventReceiver = tokio::sync::mpsc::UnboundedReceiver<Result<Event>>;

type ShutdownEmitter = tokio::sync::watch::Sender<bool>;
type ShutdownSignal = tokio::sync::watch::Receiver<bool>;

/// Configuration for an FFI worker.
///
/// [`init_with_config`] applies it only on the first call, because that call creates the global
/// worker. All subsequent calls reuse the already running worker and ignore this parameter
/// entirely. [`WorkerPool::spawn`] applies it to the newly created dedicated worker.
#[derive(Debug, Clone)]
pub struct WorkerConfig {
    /// Maximum permissible event latency. It's the time budget of one round in which the event
    /// thread waits for the events of every chat in turn. Waits are short while events arrive and
    /// grow to fill the budget while idle. A wait is at least 1ms, so the budget is exceeded when a
    /// worker serves more chats than it has milliseconds. Default: 1sec
    pub max_event_latency: Duration,

    /// The longest the event thread waits for the events of a single chat. A longer wait means
    /// fewer wake-ups while idle but slower disconnects. Default: 100ms
    pub max_poll_wait: Duration,

    /// Maximum number of chat instances the worker will serve simultaneously.
    /// Initialisation returns [`InitError::InstanceLimit`] when this limit is reached. Passing `0`
    /// is valid but prevents any chat from ever being created. Default: 10
    pub max_instances: usize,

    /// Maximum number of commands executed for a chat instance before moving to the next one.
    /// Higher values improve throughput under command bursts at the cost of increased latency for
    /// other chat instances. At least one command is always executed. Default: 2
    pub max_cmds_per_iter: usize,

    /// Maximum number of events received from a chat instance before moving to the next one.
    /// Higher values improve throughput under event bursts at the cost of increased event latency
    /// for other chat instances. At least one event is always received. Default: 10
    pub max_events_per_iter: usize,

    /// The worker name. When not set, pool workers are named `sx-worker-{n}`, where `n` is the
    /// index of the worker in its [`WorkerPool`], and the global worker is named `sx-global`. Each
    /// worker runs commands on a thread with this name and receives events on a `{name}-ev` thread.
    /// Note that Linux truncates thread names to 15 bytes in tools like `top`. Default: `None`
    pub name: Option<String>,
}

impl Default for WorkerConfig {
    fn default() -> Self {
        Self {
            max_event_latency: Duration::from_secs(1),
            max_poll_wait: Duration::from_millis(100),
            max_instances: 10,
            max_cmds_per_iter: 2,
            max_events_per_iter: 64,
            name: None,
        }
    }
}

impl WorkerConfig {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_event_latency(mut self, duration: Duration) -> Self {
        self.max_event_latency = duration;
        self
    }

    pub fn max_poll_wait(mut self, duration: Duration) -> Self {
        self.max_poll_wait = duration;
        self
    }

    pub fn max_instances(mut self, max_instances: usize) -> Self {
        self.max_instances = max_instances;
        self
    }

    pub fn max_cmds_per_iter(mut self, max_cmds: usize) -> Self {
        self.max_cmds_per_iter = max_cmds;
        self
    }

    pub fn max_events_per_iter(mut self, max_events: usize) -> Self {
        self.max_events_per_iter = max_events;
        self
    }

    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }
}

/// Open a SimpleX database with default [`WorkerConfig`] and start receiving events on the global
/// worker.
///
/// See [`init_with_config`] for full documentation.
pub async fn init(
    default_user: DefaultUser,
    db_opts: DbOpts,
) -> Result<(RawClient, RawEventQueue), InitError> {
    init_with_config(default_user, db_opts, WorkerConfig::default()).await
}

/// Open a SimpleX database and start receiving events.
///
/// Returns a [`RawClient`] for sending commands and a [`RawEventQueue`] that buffers incoming chat
/// events independently of client activity. Each init call creates a fully isolated instance with
/// its own client and event queue, shutting down one instance does not affect any other.
///
/// All FFI calls are running on the two OS threads of a single global worker: commands on one and
/// event polling on the other. The worker is created implicitly by the first call to this function
/// or to [`init`] and is shared by all instances created through them. Creating a new instance
/// blocks the command thread for the full duration of the database initialisation(including
/// migrations). Commands of all other instances wait during that time, events are still received.
///
/// To manage workers explicitly use a [`WorkerPool`] and [`WorkerHandle::init`] instead. A
/// program that never calls [`init`] or this function never creates the global worker.
///
/// # Memory
///
/// The [`RawEventQueue`] is backed by an unbounded channel. If events are not consumed they
/// accumulate indefinitely. Either process events promptly or drop the queue immediately if your
/// application does not need them.
///
///
/// # Example
///
/// ```ignore
/// let (client, mut events) = simploxide_ffi_core::init_with_config(
///     DefaultUser::bot("MyBot"),
///     DbOpts::unencrypted("./data/mybot"),
///     WorkerConfig::new().max_instances(4),
/// ).await?;
///
/// // (Optional) Drop the event queue if you're not planning to handle events
/// drop(events)
///
/// // Get SimpleX runtime version
/// let version = client.version().await?;
/// ```
pub async fn init_with_config(
    default_user: DefaultUser,
    db_opts: DbOpts,
    config: WorkerConfig,
) -> Result<(RawClient, RawEventQueue), InitError> {
    worker::init(config).spawn_chat(default_user, db_opts).await
}

/// A lightweight cheaply clonable client for sending raw requests(SimpleX commands) and receiving
/// raw responses(JSON objects).
///
/// You can use the client behind a shared reference, or you can clone it, in both cases the
/// created futures will be indpenendent from each other.
#[derive(Clone)]
pub struct RawClient {
    tx: CmdTransmitter,
    worker: worker::ClientWaker,
    shutdown: ShutdownSignal,
    database: Arc<db::DatabaseUser>,
}

impl RawClient {
    /// Send a raw SimpleX command and await its response.
    ///
    /// The command is sent immediately and the returned future directly awaits the response from
    /// the worker.
    pub async fn send(&self, command: Command) -> Result<Response> {
        let (responder, response) = tokio::sync::oneshot::channel();

        if self
            .tx
            .send(ChatCommand::Execute(command, responder))
            .is_err()
        {
            return Err(Arc::new(self.closure_reason().await));
        }

        self.worker.wake();

        match response.await {
            Ok(result) => result,
            Err(_) => Err(Arc::new(self.closure_reason().await)),
        }
    }

    // Must be called only when the instance no longer accepts commands, otherwise it waits until
    // the instance is closed. A regular close sends `true` through the shutdown channel while a
    // panicking worker drops the sender without sending anything.
    async fn closure_reason(&self) -> CallError {
        let mut shutdown = self.shutdown.clone();
        let _ = shutdown.wait_for(|closed| *closed).await;

        if *shutdown.borrow() {
            CallError::Disconnected
        } else {
            CallError::WorkerDied
        }
    }

    /// Returns the version of the underlying SimpleX runtime.
    pub async fn version(&self) -> Result<SimplexVersion, VersionError> {
        #[derive(Deserialize)]
        struct VersionResult<'a> {
            #[serde(borrow)]
            result: VersionInfo<'a>,
        }

        let output = self.send("/v".to_owned()).await?;

        let response = serde_json::from_str::<VersionResult>(&output)
            .map_err(|e| Arc::new(CallError::Sys(SysCallError::InvalidJson(e))))?
            .result
            .version_info
            .version;

        let version = response
            .parse()
            .map_err(|_| VersionError::ParseError(response.to_owned()))?;

        Ok(version)
    }

    /// Initiates a graceful shutdown and waits until the database is fully closed.
    ///
    /// All futures that got scheduled before this call will still receive their responses. All
    /// futures scheduled after this call(from cloned clients) will resolve with
    /// [`CallError::Disconnected`].
    ///
    /// If you don't care about waiting for the graceful shutdown to complete you can just drop the
    /// future, the shutdown will still be triggered
    ///
    /// ```ignore
    /// let _ = client.disconnect();
    /// ```
    ///
    /// or use [`tokio::time::timeout`] to limit the wait time
    ///
    /// ```ignore
    /// tokio::time::timeout(Duration::from_secs(5), client.disconnect())
    ///     .await
    ///     .unwrap_or_default();
    /// ```
    ///
    /// # Racing with [`Self::send`]
    ///
    /// Commands and the disconnect signal share the same FIFO channel. Whichever call enqueues
    /// first is processed first: If `disconnect` enqueues before a concurrent `send` the `send`
    /// future returns [`CallError::Disconnected`] and the command is guaranteed not to have been
    /// executed, if `send` enqueues before `disconnect` - the command executes normally.
    ///
    /// To guarantee ordering, await all `send` futures to completion before calling `disconnect`.
    pub fn disconnect(mut self) -> impl Future<Output = ()> {
        let _ = self.tx.send(ChatCommand::Disconnect);
        self.database.release();
        self.worker.wake();

        async move {
            let _ = self.shutdown.wait_for(|b| *b).await;
        }
    }
}

/// An event queue that buffers incoming SimpleX events independently of client activity.
///
/// Backed by an unbounded channel. If events are not consumed they accumulate indefinitely. Drop
/// the queue as soon as it is no longer needed. When dropped while a chat instance is active and
/// producing events, the Haskell-side queue is still drained continuously - events are discarded
/// in Rust and do not accumulate in the FFI layer.
pub struct RawEventQueue {
    receiver: EventReceiver,
}

impl RawEventQueue {
    /// Returns the next event from the queue, or `None` if the chat has shut down.
    ///
    /// If the worker serving the chat panics, the last item of the queue is
    /// [`CallError::WorkerDied`].
    pub async fn next_event(&mut self) -> Option<Result<Event>> {
        self.receiver.recv().await
    }

    /// Unwraps the queue into the underlying tokio unbounded receiver for more advanced use cases.
    pub fn into_receiver(self) -> EventReceiver {
        self.receiver
    }
}

/// The SimpleX user profile used to initialise the chat instance.
///
/// # Security
///
/// The `display_name` field is injected into a SimpleX CLI command of the form `/create {kind}
/// '{display_name}'`. It is intended to be a short, fixed, ASCII identifier chosen by the
/// application author, do not supply a user-input here to avoid command injections like:
/// "User'Name"(creates a user named "User" with bio="Name")
#[derive(Debug, Clone)]
pub struct DefaultUser {
    pub display_name: String,
    pub is_bot: bool,
}

impl DefaultUser {
    /// Creates a regular SimpleX user profile with the given display name.
    ///
    /// `name` is injected literally into `/create user '{name}'`. Use a fixed ASCII identifier;
    /// do not pass user-supplied input here.
    pub fn regular<S: Into<String>>(name: S) -> Self {
        Self {
            display_name: name.into(),
            is_bot: false,
        }
    }

    /// Creates a bot SimpleX user profile with the given display name.
    ///
    /// `name` is injected literally into `/create bot '{name}'`. Use a fixed ASCII identifier;
    /// do not pass user-supplied input here.
    pub fn bot<S: Into<String>>(name: S) -> Self {
        Self {
            display_name: name.into(),
            is_bot: true,
        }
    }
}

/// Database options for a SimpleX chat instance.
///
/// # The `prefix` field
///
/// SimpleX stores each chat instance as a set of files sharing a common path prefix. The prefix
/// is a directory path plus a filename stem: the directory part is created if absent, and the
/// stem is prepended to every database filename.
///
/// ```text
/// prefix: "data/bot" - creates ./data/bot_agent.db, ./data/bot_chat.db
/// prefix: "bot" - creates ./bot_agent.db, ./bot_chat.db
/// ```
///
/// # Overlapping prefixes
///
/// Two instances whose prefixes share the same directory and stem use the same files. Within one
/// process this is prevented: initialisation fails with [`InitError::DatabaseInUse`] while another
/// instance uses the database. If that instance is disconnected or all its clients are dropped,
/// initialisation waits until the database is closed instead.
///
/// Instances in different processes are not protected from each other. Sharing a database between
/// them produces DB errors and may corrupt it.
#[derive(Debug, Clone)]
pub struct DbOpts {
    pub prefix: String,
    pub key: Option<String>,
    pub migration: MigrationConfirmation,
}

impl DbOpts {
    /// Open an unencrypted SimpleX database at the given path prefix.
    ///
    /// See [`DbOpts`] for an explanation of what `prefix` means and the overlap rules.
    pub fn unencrypted<P: AsRef<Path>>(db_path: P) -> Self {
        Self {
            prefix: db_path.as_ref().display().to_string(),
            key: None,
            migration: MigrationConfirmation::YesUp,
        }
    }

    /// Open an encrypted SimpleX database at the given path prefix with the given passphrase.
    ///
    /// See [`DbOpts`] for an explanation of what `prefix` means and the overlap rules.
    pub fn encrypted<P: AsRef<Path>, K: Into<String>>(prefix: P, key: K) -> Self {
        Self {
            prefix: prefix.as_ref().display().to_string(),
            key: Some(key.into()),
            migration: MigrationConfirmation::YesUp,
        }
    }
}

/// Error returned by [`RawClient::send`] and delivered through [`RawEventQueue`].
#[derive(Debug)]
pub enum CallError {
    /// The FFI layer failed.
    Sys(SysCallError),
    /// The chat instance is shut down. The command was not executed.
    Disconnected,
    /// The worker serving the chat instance panicked. A command that was in flight may or
    /// may not have been executed.
    WorkerDied,
}

impl From<SysCallError> for CallError {
    fn from(value: SysCallError) -> Self {
        Self::Sys(value)
    }
}

impl std::fmt::Display for CallError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Sys(e) => e.fmt(f),
            Self::Disconnected => write!(f, "the chat instance is disconnected"),
            Self::WorkerDied => write!(f, "the worker of the chat instance panicked"),
        }
    }
}

impl std::error::Error for CallError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Sys(e) => Some(e),
            Self::Disconnected | Self::WorkerDied => None,
        }
    }
}

/// Error returned when a chat instance cannot be initialised.
#[derive(Debug)]
pub enum InitError {
    /// The FFI layer or the SimpleX database failed.
    Sys(SysInitError),
    /// The worker already serves [`WorkerConfig::max_instances`] chats.
    InstanceLimit,
    /// The database prefix or the display name of the default user is too long.
    InputTooLong,
    /// Another instance in this process uses the database.
    DatabaseInUse,
    /// The worker panicked.
    WorkerDied,
}

impl From<SysInitError> for InitError {
    fn from(value: SysInitError) -> Self {
        Self::Sys(value)
    }
}

impl From<SysCallError> for InitError {
    fn from(value: SysCallError) -> Self {
        Self::Sys(value.into())
    }
}

impl std::fmt::Display for InitError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Sys(e) => e.fmt(f),
            Self::InstanceLimit => write!(f, "the worker reached its instance limit"),
            Self::InputTooLong => write!(f, "the database prefix or the display name is too long"),
            Self::DatabaseInUse => write!(f, "the database is used by another chat instance"),
            Self::WorkerDied => write!(f, "the worker panicked"),
        }
    }
}

impl std::error::Error for InitError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Sys(e) => Some(e),
            Self::InstanceLimit | Self::InputTooLong | Self::DatabaseInUse | Self::WorkerDied => {
                None
            }
        }
    }
}

/// Error returned by [`RawClient::version`].
#[derive(Debug)]
pub enum VersionError {
    Ffi(Arc<CallError>),
    ParseError(String),
}

impl From<Arc<CallError>> for VersionError {
    fn from(value: Arc<CallError>) -> Self {
        Self::Ffi(value)
    }
}

impl std::fmt::Display for VersionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Ffi(e) => e.fmt(f),
            Self::ParseError(s) => {
                write!(
                    f,
                    "Cannot parse version, expected format: '<major>.<minor>.<patch>.<hotfix>', got {s:?}"
                )
            }
        }
    }
}

impl std::error::Error for VersionError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Ffi(e) => Some(e),
            Self::ParseError(_) => None,
        }
    }
}

enum ChatCommand {
    Execute(Command, FfiResponder),
    Disconnect,
}
