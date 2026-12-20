//! Request registration and response routing task

use crate::transmission::{self, Transmitter};

use super::{Error, RequestId, Response, Result, ShutdownGuard};

use std::sync::Arc;
use tokio::sync::{mpsc, oneshot};
use tokio_tungstenite::tungstenite;
use tokio_util::sync::CancellationToken;

pub type Responder = oneshot::Sender<Result<Response>>;

type CommandSender = mpsc::UnboundedSender<ClientCommand>;
type CommandReceiver = mpsc::UnboundedReceiver<ClientCommand>;

type ResponseSender = mpsc::UnboundedSender<DeliveryCommand>;
type ResponseReceiver = mpsc::UnboundedReceiver<DeliveryCommand>;

/// Splitting a router into a client part and a dispatcher(ResponseRouter) part is necessary to
/// handle graceful shutdown correctly. With a single channel it would be impossible to block
/// clients from booking new request `corrIds` after shutdown is initiated because the same channel
/// is used to receive responses from the dispatcher task.
///
/// The split allows to receive responses but stop receiving new booking requests.
pub fn init(
    transmitter: Transmitter,
    dispatching_cancellator: CancellationToken,
    transmission_interrupter: transmission::Interrupter,
    shutdown: ShutdownGuard,
) -> (ClientRouter, ResponseRouter) {
    let (client_sender, client_receiver) = mpsc::unbounded_channel();
    let (response_sender, response_receiver) = mpsc::unbounded_channel();

    tokio::spawn(async move {
        routing_task(
            client_receiver,
            response_receiver,
            transmitter,
            dispatching_cancellator,
            transmission_interrupter,
        )
        .await;
        drop(shutdown);
    });

    (
        ClientRouter {
            sender: client_sender,
        },
        ResponseRouter {
            sender: response_sender,
        },
    )
}

#[derive(Clone)]
pub struct ClientRouter {
    sender: CommandSender,
}

impl ClientRouter {
    /// Returns the [`tungstenite::Error::AlreadyClosed`] after shutdown was called or when
    /// connection was lost due to an internal WS error.
    pub fn request(&self, id: RequestId, command: String, responder: Responder) -> Result {
        self.sender
            .send(ClientCommand::Request {
                id,
                command,
                responder,
            })
            .map_err(|_| Arc::new(tungstenite::Error::AlreadyClosed))
    }

    /// Initiates graceful shutdown
    pub fn shutdown(self) {
        // Ignoring the error because the task could be already shut down
        let _ = self.sender.send(ClientCommand::Shutdown);
    }
}

#[derive(Clone)]
pub struct ResponseRouter {
    sender: ResponseSender,
}

impl ResponseRouter {
    /// Delivers a response to the awaiting future
    pub fn deliver(&self, id: RequestId, response: Response) {
        // A missing router means that nobody is waiting for the result
        if self
            .sender
            .send(DeliveryCommand::Deliver { id, response })
            .is_err()
        {
            log::warn!("Dropping response for corrId {id}: router task already finished");
        }
    }

    /// Initiates emergency shutdown due to internal [`tungstenite::Error`]
    pub fn shutdown(self, err: Error) {
        // A missing router means that nobody is waiting for the result
        let _ = self.sender.send(DeliveryCommand::Shutdown(err));
    }
}

async fn routing_task(
    mut client_commands: CommandReceiver,
    mut responses: ResponseReceiver,
    transmitter: Transmitter,
    dispatching_cancellator: CancellationToken,
    transmission_interrupter: transmission::Interrupter,
) {
    let mut router = InnerRouter::new();

    let internal_error = normal_operation(
        &mut router,
        &transmitter,
        &mut client_commands,
        &mut responses,
    )
    .await;

    if let Some(err) = internal_error {
        let _ = transmission_interrupter.send(Arc::clone(&err));
        error_handler(router, client_commands, responses, err).await;
        return;
    }

    // The transmission task sends everything that is still queued and finishes by itself
    drop(transmitter);

    if let Err(err) = graceful_shutdown(&mut router, &mut client_commands, &mut responses).await {
        let _ = transmission_interrupter.send(Arc::clone(&err));
        error_handler(router, client_commands, responses, err).await;
    } else {
        dispatching_cancellator.cancel();
    }

    log::debug!("Router task finished");
}

/// Deliver responses to the awaiting futures
async fn normal_operation(
    router: &mut InnerRouter,
    transmitter: &Transmitter,
    client_commands: &mut CommandReceiver,
    responses: &mut ResponseReceiver,
) -> Option<Error> {
    loop {
        tokio::select! {
            cmd = client_commands.recv() => {
                match cmd {
                    // Register corrId for a response and only then send the request, so that the
                    // response can never outrun its booking
                    Some(ClientCommand::Request { id, command, responder }) => {
                        router.book(id, responder);

                        if let Err(err) = transmitter.make_request(id, command) {
                            router.deliver(id, Err(err));
                        }
                    }
                    // "disconnect()" explicitly called
                    Some(ClientCommand::Shutdown) => {
                        client_commands.close();
                        break None;
                    }
                    // All clients were dropped so the client_commands channel must be closed at
                    // this point
                    None => {
                        assert!(client_commands.is_closed());
                        break None;
                    }
                }
            }

            response = responses.recv() => {
                match response {
                    // Deliver response by corrId
                    Some(DeliveryCommand::Deliver { id, response }) =>  {
                        if !router.deliver(id, Ok(response)) {
                            log::error!("Dropping response for unknown corrId {id}");
                        }
                    }
                    // WS error
                    Some(DeliveryCommand::Shutdown(err)) =>  {
                        log::error!("Terminating the router task due to an error: {err}");
                        client_commands.close();
                        break Some(err);
                    }
                    // The dispatcher got dropped without reporting an error, e.g. on a runtime
                    // shutdown
                    None => {
                        log::debug!("Dispatcher task is gone, terminating the router task");
                        client_commands.close();
                        break Some(Arc::new(tungstenite::Error::ConnectionClosed));
                    }
                }
            }
        }
    }
}

/// Wait for all scheduled futures to receive their responses before dropping the connection.
async fn graceful_shutdown(
    router: &mut InnerRouter,
    client_commands: &mut CommandReceiver,
    responses: &mut ResponseReceiver,
) -> Result {
    while let Some(cmd) = client_commands.recv().await {
        match cmd {
            // All requests after the shutdown signal are considered failed.
            ClientCommand::Request { responder, .. } => {
                let _ = responder.send(Err(Arc::new(tungstenite::Error::AlreadyClosed)));
            }
            ClientCommand::Shutdown => {
                log::warn!(
                    "Ignoring another disconnect() call because the client is already shutting down"
                );
            }
        }
    }

    while !router.table.is_empty() {
        match responses.recv().await {
            // Deliver response by corrId
            Some(DeliveryCommand::Deliver { id, response }) => {
                if !router.deliver(id, Ok(response)) {
                    log::error!("Dropping response for unknown corrId {id}");
                }
            }
            // WS_error
            Some(DeliveryCommand::Shutdown(err)) => {
                log::error!("Terminating the router task due to an error: {err}");
                return Err(err);
            }
            None => {
                log::debug!("Dispatcher task is gone, terminating the router task");
                return Err(Arc::new(tungstenite::Error::ConnectionClosed));
            }
        }
    }

    Ok(())
}

/// Distribute internal error between all awaiting futures.
async fn error_handler(
    router: InnerRouter,
    mut client_commands: CommandReceiver,
    mut receiver: ResponseReceiver,
    error: Error,
) {
    receiver.close();

    while let Some(cmd) = client_commands.recv().await {
        match cmd {
            ClientCommand::Request { responder, .. } => {
                let _ = responder.send(Err(Arc::clone(&error)));
            }
            ClientCommand::Shutdown => {
                log::warn!(
                    "Ignoring disconnect() call because the client is already shutting down"
                );
            }
        }
    }

    for (_, responder) in router.table.into_iter() {
        let _ = responder.send(Err(Arc::clone(&error)));
    }
}

#[derive(Debug)]
enum DeliveryCommand {
    Deliver { id: RequestId, response: Response },
    Shutdown(Error),
}

enum ClientCommand {
    Request {
        id: RequestId,
        command: String,
        responder: Responder,
    },
    Shutdown,
}

#[derive(Default)]
struct InnerRouter {
    table: rustc_hash::FxHashMap<RequestId, Responder>,
}

impl InnerRouter {
    fn new() -> Self {
        Self::default()
    }

    fn book(&mut self, id: RequestId, responder: Responder) {
        let prev = self.table.insert(id, responder);
        assert!(prev.is_none(), "Request ID cannot be duplicated");
    }

    fn deliver(&mut self, id: RequestId, result: Result<Response>) -> bool {
        if let Some(responder) = self.table.remove(&id) {
            // Not the router's business whether the future awaiting the response got dropped or not
            let _ = responder.send(result);
            true
        } else {
            false
        }
    }
}
