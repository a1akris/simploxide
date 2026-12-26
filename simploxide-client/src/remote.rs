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

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::Hook;

/// Where the pending call waits for its session code
#[derive(Default)]
struct Slot {
    responder: Option<oneshot::Sender<Result<String, BadResponseError>>>,
    is_ended: bool,
}

/// Can be obtained via [`EventStream::hook_remote_control`](crate::EventStream::hook_remote_control).
pub struct CtrlHandle {
    slot: Mutex<Slot>,
    pending_call: tokio::sync::Mutex<()>,
}

impl CtrlHandle {
    pub(crate) fn new() -> Self {
        Self {
            slot: Mutex::default(),
            pending_call: tokio::sync::Mutex::default(),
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
    ///
    /// Fails with [`CtrlError::EventStreamClosed`] if the event stream of the handle ends or is
    /// dropped, also when that happened before the call.
    pub async fn accept_remote_ctrl<C: ClientApi>(
        &self,
        client: &C,
        link: &str,
    ) -> Result<(), CtrlError<C::Error>> {
        let _pending = self.pending_call.lock().await;
        let (tx, rx) = oneshot::channel();

        {
            let mut slot = self.slot();

            if slot.is_ended {
                return Err(CtrlError::EventStreamClosed);
            }

            slot.responder = Some(tx);
        }

        let res = try_accept(client, link, rx).await;

        if res.is_err() {
            self.slot().responder.take();
        }

        res
    }

    fn slot(&self) -> MutexGuard<'_, Slot> {
        // Each change of the slot is complete before anything can panic
        self.slot.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn emit(&self, value: Result<String, BadResponseError>) {
        if let Some(sender) = self.slot().responder.take() {
            let _ = sender.send(value);
        }
    }

    /// No more events will arrive
    fn end(&self) {
        let mut slot = self.slot();
        slot.is_ended = true;
        slot.responder = None;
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

    fn on_end(&self) {
        self.end();
    }
}

/// Connects the handle to the event stream that delivers its events
pub(crate) struct CtrlHook(Arc<CtrlHandle>);

impl CtrlHook {
    pub(crate) fn new(handle: Arc<CtrlHandle>) -> Self {
        Self(handle)
    }
}

impl Hook for CtrlHook {
    fn should_intercept(&self, kind: EventKind) -> bool {
        self.0.should_intercept(kind)
    }

    fn intercept_event(&self, event: Event) {
        self.0.intercept_event(event);
    }

    fn on_end(&self) {
        self.0.end();
    }
}

/// The stream drops its hooks with itself
impl Drop for CtrlHook {
    fn drop(&mut self) {
        self.0.end();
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

#[cfg(test)]
mod tests {
    use futures::{FutureExt as _, StreamExt as _};
    use serde::Deserialize;
    use simploxide_api_types::client_api::{ClientApiError, FfiResponseShape};
    use tokio::sync::mpsc;

    use std::{pin::pin, time::Duration};

    use super::*;
    use crate::EventStream;

    const DEADLINE: Duration = Duration::from_secs(1);

    #[derive(Debug)]
    struct FakeError;

    impl std::fmt::Display for FakeError {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            write!(f, "{self:?}")
        }
    }

    impl std::error::Error for FakeError {}

    impl From<BadResponseError> for FakeError {
        fn from(_: BadResponseError) -> Self {
            Self
        }
    }

    impl ClientApiError for FakeError {
        fn bad_response(&self) -> Option<&BadResponseError> {
            None
        }

        fn bad_response_mut(&mut self) -> Option<&mut BadResponseError> {
            None
        }
    }

    /// Accepts the connection to the controller
    struct Fake;

    impl ClientApi for Fake {
        type ResponseShape<'de, T: 'de + Deserialize<'de>> = FfiResponseShape<T>;
        type Error = FakeError;

        async fn send_raw(&self, command: String) -> Result<String, FakeError> {
            let response = if command.starts_with("/verify ") {
                let remote_ctrl =
                    serde_json::json!({ "remoteCtrlId": 1, "ctrlDeviceName": "desktop" });
                serde_json::json!({ "type": "remoteCtrlConnected", "remoteCtrl": remote_ctrl })
            } else {
                let version = serde_json::json!({ "minVersion": "1", "maxVersion": "1" });
                serde_json::json!({
                    "type": "remoteCtrlConnecting",
                    "ctrlAppInfo": { "appVersionRange": version, "deviceName": "desktop" },
                    "appVersion": "1",
                })
            };

            Ok(serde_json::json!({ "result": response }).to_string())
        }
    }

    fn event(content: serde_json::Value) -> Event {
        serde_json::from_value(content).unwrap()
    }

    fn session_code() -> Event {
        event(serde_json::json!({ "type": "remoteCtrlSessionCode", "sessionCode": "code" }))
    }

    fn session_stopped() -> Event {
        event(serde_json::json!({
            "type": "remoteCtrlStopped",
            "rcsState": { "type": "starting" },
            "rcStopReason": { "type": "disconnected" },
        }))
    }

    fn session() -> (
        Arc<CtrlHandle>,
        mpsc::UnboundedSender<Event>,
        EventStream<Event>,
    ) {
        let (backend, events) = mpsc::unbounded_channel();
        let (handle, events) = EventStream::from(events).hook_remote_control();

        (handle, backend, events)
    }

    #[tokio::test]
    async fn accepting_fails_when_the_stream_ends() {
        let (handle, backend, mut events) = session();
        let mut accept = pin!(handle.accept_remote_ctrl(&Fake, "link"));
        assert!((&mut accept).now_or_never().is_none());

        drop(backend);
        assert!(events.next().await.is_none());

        let result = tokio::time::timeout(DEADLINE, accept).await;
        assert!(matches!(
            result.expect("The call hangs"),
            Err(CtrlError::EventStreamClosed)
        ));
    }

    #[tokio::test]
    async fn accepting_fails_when_the_stream_is_dropped() {
        let (handle, _backend, events) = session();
        let mut accept = pin!(handle.accept_remote_ctrl(&Fake, "link"));
        assert!((&mut accept).now_or_never().is_none());

        drop(events);

        let result = tokio::time::timeout(DEADLINE, accept).await;
        assert!(matches!(
            result.expect("The call hangs"),
            Err(CtrlError::EventStreamClosed)
        ));
    }

    #[tokio::test]
    async fn a_second_call_leaves_the_pending_one_alone() {
        let (handle, backend, mut events) = session();
        let mut first = pin!(handle.accept_remote_ctrl(&Fake, "link"));
        assert!((&mut first).now_or_never().is_none());

        let mut second = pin!(handle.accept_remote_ctrl(&Fake, "link"));
        assert!((&mut second).now_or_never().is_none());
        backend.send(session_code()).unwrap();
        assert!(events.next().await.is_some());

        let result = tokio::time::timeout(DEADLINE, first).await;
        assert!(result.expect("The call hangs").is_ok());
    }

    #[tokio::test]
    async fn a_waiting_call_succeeds_after_the_pending_one_has_failed() {
        let (handle, backend, mut events) = session();
        let mut first = pin!(handle.accept_remote_ctrl(&Fake, "link"));
        assert!((&mut first).now_or_never().is_none());
        let mut second = pin!(handle.accept_remote_ctrl(&Fake, "link"));
        assert!((&mut second).now_or_never().is_none());

        backend.send(session_stopped()).unwrap();
        assert!(events.next().await.is_some());
        assert!(first.await.is_err());
        assert!((&mut second).now_or_never().is_none());
        backend.send(session_code()).unwrap();
        assert!(events.next().await.is_some());

        let result = tokio::time::timeout(DEADLINE, second).await;
        assert!(result.expect("The call hangs").is_ok());
    }

    #[tokio::test]
    async fn accepting_after_the_end_of_the_events_fails_at_once() {
        let (handle, _backend, events) = session();
        drop(events);

        let result = handle.accept_remote_ctrl(&Fake, "link").now_or_never();

        assert!(matches!(result, Some(Err(CtrlError::EventStreamClosed))));
    }
}
