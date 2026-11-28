//! Remote controller support.
//!
//! Allows a bot to accept an incoming remote control session from a SimpleX Desktop client,
//! giving the desktop live access to the bot's SimpleX instance.
//!
//! # Usage
//!
//! ```ignore
//! let (rc, events) = events.hook_remote_control();
//!
//! tokio::spawn(async move { bot.run(events).await });
//!
//! // connection link received from admin via DM
//! bot.accept_remote_ctrl(&rc, &connection_link).await?;
//! ```

use simploxide_api_types::{
    client_api::{BadResponseError, ClientApi},
    events::{Event, EventKind},
};
use tokio::sync::oneshot;

use std::sync::Mutex;

use crate::Hook;

type Slot = Mutex<Option<oneshot::Sender<Result<String, BadResponseError>>>>;

/// Can be obtained via [`EventStream::hook_remote_control`](crate::EventStream::hook_remote_control).
pub struct CtrlHandle {
    slot: Slot,
}

impl CtrlHandle {
    pub(crate) fn new() -> Self {
        Self {
            slot: Mutex::new(None),
        }
    }

    /// Connect to a remote controller using the connection link obtained via SimpleX-Desktop ->
    /// link mobile device menu.
    ///
    /// # Deadlock warning
    ///
    /// This method awaits a `remoteCtrlSessionCode` event that only arrives when the event loop is
    /// running concurrently. Calling this method from a sequential handler blocks the event loop
    /// and deadlocks. Only call from a concurrent handler or outside the event dispatching logic
    /// entirely.
    pub async fn accept_remote_ctrl<C: ClientApi>(
        &self,
        client: &C,
        link: &str,
    ) -> Result<(), CtrlError<C::Error>> {
        let (tx, rx) = oneshot::channel();
        *self.slot.lock().unwrap() = Some(tx);

        let res = try_accept(client, link, rx).await;

        if res.is_err() {
            self.slot.lock().unwrap().take();
        }

        res
    }

    fn emit(&self, value: Result<String, BadResponseError>) {
        if let Ok(mut slot) = self.slot.lock()
            && let Some(sender) = slot.take()
        {
            let _ = sender.send(value);
        }
    }
}

impl Hook for CtrlHandle {
    fn should_intercept(&self, kind: EventKind) -> bool {
        matches!(
            kind,
            EventKind::RemoteCtrlSessionCode | EventKind::RemoteCtrlStopped
        )
    }

    fn intercept_event(&self, event: Event) {
        match event {
            Event::RemoteCtrlSessionCode(ev) => {
                self.emit(Ok(ev.session_code.clone()));
            }
            Event::RemoteCtrlStopped(ev) => {
                let json = serde_json::to_value(ev.as_ref())
                    .unwrap_or_else(|_| serde_json::json!({"type": "remoteCtrlStopped"}));
                self.emit(Err(BadResponseError::Undocumented(json)));
            }
            _ => (),
        }
    }
}

async fn try_accept<C: ClientApi>(
    client: &C,
    link: &str,
    rx: oneshot::Receiver<Result<String, BadResponseError>>,
) -> Result<(), CtrlError<C::Error>> {
    client
        .connect_remote_ctrl(link.to_owned())
        .await
        .map_err(CtrlError::Api)?;

    let code = rx
        .await
        .map_err(|_| CtrlError::EventStreamClosed)?
        .map_err(CtrlError::BadResponse)?;

    client
        .verify_remote_ctrl_session(code)
        .await
        .map_err(CtrlError::Api)?;

    Ok(())
}

#[derive(Debug)]
pub enum CtrlError<E> {
    /// The API call failed.
    Api(E),
    /// The event stream was closed before the session code event arrived.
    EventStreamClosed,
    /// The chat returned an unexpected or error response.
    BadResponse(BadResponseError),
}

impl<E: std::fmt::Display> std::fmt::Display for CtrlError<E> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Api(e) => write!(f, "{e}"),
            Self::EventStreamClosed => {
                write!(f, "event stream closed before session code arrived")
            }
            Self::BadResponse(e) => write!(f, "unexpected remote control response: {e}"),
        }
    }
}

impl<E: 'static + std::error::Error> std::error::Error for CtrlError<E> {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Api(e) => Some(e),
            Self::EventStreamClosed => None,
            Self::BadResponse(e) => Some(e),
        }
    }
}
