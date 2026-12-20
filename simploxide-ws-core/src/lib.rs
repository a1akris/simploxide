#![cfg_attr(docsrs, feature(doc_cfg))]
//! A fully asynchronous raw SimpleX websocket client that provides:
//!
//! 1. Requests batching under a heavy load.
//!
//! 2. Complete asynchronicity: futures created by the same instance of a client are fully
//!    independent from each other. The event queue receives events independently from client
//!    actions.
//!
//! 3. Graceful shutdown with strong guarantees:
//!     - All futures scheduled before the `.disconnect` call are guaranteed to receive their
//!       responses. All futures scheduled after the `.disconnect` call are guaranteed to receive the
//!       [`tungstenite::Error::AlreadyClosed`] error.
//!
//!     - If the web socket connection drops due to an error all buffered responses are guaranteed
//!       to be delivered to corresponding futures. All other pending futures are guaranteed to be
//!       resolved with the web socket error.
//!
//!     - You will receive events for as long as there are futures awaiting responses. After all
//!       futures are resolved you will receive all buffered events and then the event queue will be
//!       closed.
//!
//! See [README on GitHub](https://github.com/a1akris/simploxide/tree/main/simploxide-ws-core) for diagrams
//! demonstrating how all this works under the hood.
//!
//! -----
//!
//! _Current implementation heavily depends on `tokio` runtime and won't work with other
//! executors._

mod dispatcher;
mod router;
mod transmission;

pub use dispatcher::{EventQueue, EventReceiver};
pub use simploxide_core::SimplexVersion;
pub use tokio_tungstenite::{self, tungstenite};

use futures::StreamExt;
use serde::Deserialize;
use simploxide_core::VersionInfo;
use tokio::sync::{oneshot, watch};
use tokio_tungstenite::{
    MaybeTlsStream, WebSocketStream, connect_async_with_config,
    tungstenite::{Message, client::IntoClientRequest as _, protocol::WebSocketConfig},
};
use tokio_util::sync::CancellationToken;

use router::ClientRouter;

use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

pub type Event = String;
pub type Response = Event;
pub type Error = Arc<tungstenite::Error>;
pub type Result<T = ()> = ::std::result::Result<T, Error>;
pub type RawEventQueue = EventQueue;

type WsOut =
    futures::stream::SplitSink<WebSocketStream<MaybeTlsStream<tokio::net::TcpStream>>, Message>;
type WsIn = futures::stream::SplitStream<WebSocketStream<MaybeTlsStream<tokio::net::TcpStream>>>;

// Nothing is ever sent through this channel. Each connection task holds a guard until it finishes
type ShutdownGuard = watch::Sender<()>;
type ShutdownSignal = watch::Receiver<()>;

static REQUEST_ID: AtomicUsize = AtomicUsize::new(0);

// A single response can carry whole contact or member lists, and exceeding the limit drops the
// connection
const MAX_RESPONSE_SIZE: usize = 256 << 20;

#[cfg(feature = "cli")]
pub mod cli;

type RequestId = usize;
fn next_request_id() -> RequestId {
    REQUEST_ID.fetch_add(1, Ordering::Relaxed)
}

/// Connect to the running SimpleX daemon by websocket URI.
///
/// Returns a [RawClient] for sending commands and a [RawEventQueue] that buffers incoming chat
/// events independently of client activity.
///
/// # Security
///
/// - SimpleX CLI does not support TLS URIs("wss://") and will fail at the handshake. The web
///   socket carries unencrypted unauthenticated traffic. Bind the daemon to
///   localhost(`ws://127.0.0.1:{port}`) only. Any process or host that can reach the port has full,
///   unauthenticated control over the daemon, can intercept events and execute arbitrary commands.
///
/// # Multiple connections
///
/// The daemon has a single event queue shared by all connections, so each event is delivered to
/// only one of them, even if that connection's [`RawEventQueue`] was dropped. Use one connection per
/// daemon and clone the [`RawClient`].
///
/// # Memory
///
/// The [`RawEventQueue`] is backed by an unbounded channel. If events are not consumed they
/// accumulate indefinitely. Either process events promptly or drop the queue immediately if your
/// application does not need them.
///
/// # Example
///
/// ```ignore
/// let (client, events) = simploxide_ws_core::connect("ws://127.0.0.1:5225").await?;
///
/// // (Optional) Drop the event queue if you're not planning to handle events
/// drop(events);
///
/// let current_user  = client.send("/user".to_owned()).await?;
/// println!("{current_user}");
/// ```
pub async fn connect(simplex_daemon_url: &str) -> tungstenite::Result<(RawClient, RawEventQueue)> {
    let connection_request = simplex_daemon_url.into_client_request()?;
    let config = WebSocketConfig::default()
        .max_frame_size(Some(MAX_RESPONSE_SIZE))
        .max_message_size(Some(MAX_RESPONSE_SIZE));
    let (sockstream, _) = connect_async_with_config(connection_request, Some(config), true).await?;
    let (ws_out, ws_in) = sockstream.split();

    let dispatching_cancellator = CancellationToken::new();
    let (transmission_interrupter, transmission_interrupted) = oneshot::channel();
    let (shutdown_guard, shutdown) = watch::channel(());

    let tx = transmission::init(ws_out, transmission_interrupted, shutdown_guard.clone());
    let (client_router, response_router) = router::init(
        tx,
        dispatching_cancellator.clone(),
        transmission_interrupter,
        shutdown_guard.clone(),
    );
    let event_queue = dispatcher::init(
        ws_in,
        response_router,
        dispatching_cancellator,
        shutdown_guard,
    );

    Ok((
        RawClient {
            router: client_router,
            shutdown,
        },
        event_queue,
    ))
}

/// A lightweight cheaply clonable client capable of sending raw requests(SimpleX commands) and
/// receiving raw responses(JSON objects).
///
/// You can use the client behind a shared reference, or you can clone it, in both cases the
/// created futures will be independent from each other.
#[derive(Clone)]
pub struct RawClient {
    router: ClientRouter,
    shutdown: ShutdownSignal,
}

impl RawClient {
    /// Send a raw SimpleX request that is a SimpleX CLI command.
    ///
    /// The actual request sending part always resolves immediately so the `send(..).await` call
    /// directly awaits the response.
    pub async fn send(&self, command: String) -> Result<Response> {
        let id = next_request_id();
        let (responder, response) = oneshot::channel();

        self.router.request(id, command, responder)?;

        response
            .await
            // The router is gone without answering, e.g. the runtime that owned the connection
            // was shut down
            .unwrap_or_else(|_| Err(Arc::new(tungstenite::Error::ConnectionClosed)))
    }

    /// Returns the version of the underlying SimpleX runtime.
    pub async fn version(&self) -> std::result::Result<SimplexVersion, VersionError> {
        #[derive(Deserialize)]
        struct VersionResponse<'a> {
            #[serde(borrow)]
            resp: VersionInfo<'a>,
        }

        let output = self.send("/v".to_owned()).await?;

        let response = serde_json::from_str::<VersionResponse>(&output)
            .map_err(VersionError::InvalidJson)?
            .resp
            .version_info
            .version;

        let version = response
            .parse()
            .map_err(|_| VersionError::ParseError(response.to_owned()))?;

        Ok(version)
    }

    /// Initiates a graceful shutdown and waits until it is complete. Returns only after the
    /// connection is fully closed.
    ///
    /// All futures that got scheduled before this call will still receive their responses. All
    /// futures scheduled after this call(from cloned clients) will resolve immediately with
    /// [`tungstenite::Error::AlreadyClosed`].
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
    /// If [`Self::send`] and [`Self::disconnect`] are called concurrently from different threads
    /// the outcome depends on scheduling. If `send` gets ahead, it will receive a response as
    /// normal. If `disconnect` gets ahead, the request is never sent to the server and the `send`
    /// future will receive [`tungstenite::Error::AlreadyClosed`].
    pub fn disconnect(mut self) -> impl Future<Output = ()> {
        self.router.shutdown();
        async move {
            // Fails once all guards are dropped
            let _ = self.shutdown.changed().await;
        }
    }
}

#[derive(Debug)]
pub enum VersionError {
    Ws(Error),
    InvalidJson(serde_json::Error),
    ParseError(String),
    Timeout,
}

impl From<Error> for VersionError {
    fn from(value: Error) -> Self {
        Self::Ws(value)
    }
}

impl std::fmt::Display for VersionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Ws(e) => e.fmt(f),
            Self::InvalidJson(e) => write!(f, "Cannot parse the version json: {e}"),
            Self::ParseError(s) => {
                write!(
                    f,
                    "Cannot parse version, expected format: '<major>.<minor>.<patch>.<hotfix>', got {s:?}"
                )
            }
            Self::Timeout => {
                write!(f, "Cannot get version, request timed out")
            }
        }
    }
}

impl std::error::Error for VersionError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Ws(e) => Some(e),
            Self::InvalidJson(e) => Some(e),
            Self::ParseError(_) | Self::Timeout => None,
        }
    }
}
