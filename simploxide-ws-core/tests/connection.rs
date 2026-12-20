mod common;

use futures::{StreamExt as _, future::join_all};
use serde_json::json;
use simploxide_ws_core::{RawClient, RawEventQueue, Result, connect, tungstenite};
use tokio::sync::mpsc::error::TryRecvError;

use common::{body, echo, next_request, respond, send_json, serve, within};

use std::{
    future::{Future, poll_fn},
    pin::Pin,
    task::Poll,
};

#[tokio::test(flavor = "multi_thread", worker_threads = 32)]
async fn concurrent_senders_get_their_own_responses() {
    const CONNECTIONS: usize = 64;
    const SENDERS: usize = 4;
    const REQUESTS: usize = 1000;

    let connections = (0..CONNECTIONS).map(|connection| async move {
        let (url, _server) = serve(echo).await;
        let (client, _) = connect(&url).await.unwrap();

        let senders = (0..SENDERS).map(|sender| {
            let client = client.clone();

            tokio::spawn(async move {
                for request in 0..REQUESTS {
                    let command = format!("{connection}-{sender}-{request}");
                    let response = client.send(command.clone()).await.unwrap();
                    assert_eq!(body(&response), command);
                }
            })
        });

        for result in join_all(senders).await {
            result.unwrap();
        }
    });

    within(join_all(connections)).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn requests_made_before_disconnect_are_answered_by_a_slow_reader() {
    const REQUESTS: usize = 200;

    let (url, server) = serve(|socket| async {
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        echo(socket).await
    })
    .await;
    let (client, _) = connect(&url).await.unwrap();

    let payload = "x".repeat(200_000);
    let mut sends: Vec<_> = (0..REQUESTS)
        .map(|i| Box::pin(client.send(format!("{i} {payload}"))))
        .collect();
    enqueue(&mut sends).await;

    let disconnect = client.clone().disconnect();
    let (responses, ()) = within(async { tokio::join!(join_all(sends), disconnect) }).await;

    for (i, response) in responses.into_iter().enumerate() {
        assert!(body(&response.unwrap()).starts_with(&format!("{i} ")));
    }
    assert_eq!(within(server).await.unwrap().len(), REQUESTS);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn disconnect_never_hangs_and_rejected_requests_are_never_sent() {
    for iteration in 0..500 {
        let (url, server) = serve(echo).await;
        let (client, _) = connect(&url).await.unwrap();

        let senders: Vec<_> = (0..4)
            .map(|sender| {
                let client = client.clone();

                tokio::spawn(async move {
                    let mut answered = Vec::new();

                    for request in 0.. {
                        let command = format!("{sender}-{request}");

                        match client.send(command.clone()).await {
                            Ok(_) => answered.push(command),
                            Err(e) => {
                                assert!(matches!(*e, tungstenite::Error::AlreadyClosed), "{e}");
                                break;
                            }
                        }
                    }

                    answered
                })
            })
            .collect();

        for _ in 0..iteration % 64 {
            tokio::task::yield_now().await;
        }

        within(client.disconnect()).await;

        let mut answered: Vec<String> = within(join_all(senders))
            .await
            .into_iter()
            .flat_map(|result| result.unwrap())
            .collect();
        let mut received = within(server).await.unwrap();

        answered.sort();
        received.sort();
        assert_eq!(answered, received, "iteration {iteration}");
    }
}

#[tokio::test]
async fn close_frame_resolves_pending_requests() {
    let (url, _server) = serve(|mut socket| async move {
        answer_half(&mut socket).await;
        socket.close(None).await.unwrap();
        while socket.next().await.is_some() {}
    })
    .await;

    let (results, events) = send_until_connection_ends(&url).await;

    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), PENDING / 2);
    for error in results.into_iter().filter_map(|r| r.err()) {
        assert!(
            matches!(*error, tungstenite::Error::ConnectionClosed),
            "{error}"
        );
    }
    assert_error_then_closed(events).await;
}

#[tokio::test]
async fn fin_resolves_pending_requests() {
    let (url, _server) = serve(|mut socket| async move {
        answer_half(&mut socket).await;
    })
    .await;

    let (results, events) = send_until_connection_ends(&url).await;

    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), PENDING / 2);
    assert_error_then_closed(events).await;
}

#[tokio::test]
async fn rst_resolves_pending_requests() {
    let (url, _server) = serve(|mut socket| async move {
        answer_half(&mut socket).await;
        socket.get_ref().set_zero_linger().unwrap();
    })
    .await;

    let (results, events) = send_until_connection_ends(&url).await;

    assert!(results.iter().filter(|r| r.is_err()).count() >= PENDING / 2);
    assert_error_then_closed(events).await;
}

#[tokio::test]
async fn unknown_correlation_ids_do_not_affect_other_requests() {
    let (url, _server) = serve(|mut socket| async move {
        while let Some(request) = next_request(&mut socket).await {
            respond(&mut socket, "999999999999", "never requested").await;
            respond(&mut socket, &request.corr_id, &request.cmd).await;
            respond(&mut socket, &request.corr_id, "duplicate").await;
        }
    })
    .await;
    let (client, _) = connect(&url).await.unwrap();

    for command in ["first", "second", "third"] {
        let response = within(client.send(command.to_owned())).await.unwrap();
        assert_eq!(body(&response), command);
    }

    within(client.disconnect()).await;
}

#[tokio::test]
async fn responses_above_the_default_frame_limit_arrive() {
    const SIZE: usize = 17 << 20;

    let (url, _server) = serve(|mut socket| async move {
        while let Some(request) = next_request(&mut socket).await {
            respond(&mut socket, &request.corr_id, &"x".repeat(SIZE)).await;
        }
    })
    .await;
    let (client, _) = connect(&url).await.unwrap();

    let response = within(client.send("big".to_owned())).await.unwrap();
    assert_eq!(body(&response).len(), SIZE);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn event_queue_is_complete_and_closed_once_disconnect_resolves() {
    const REQUESTS: usize = 10;

    for iteration in 0..500 {
        let (url, _server) = serve(|mut socket| async move {
            while let Some(request) = next_request(&mut socket).await {
                send_json(&mut socket, json!({ "resp": "event" })).await;
                respond(&mut socket, &request.corr_id, &request.cmd).await;
            }
        })
        .await;
        let (client, events) = connect(&url).await.unwrap();

        for i in 0..REQUESTS {
            within(client.send(i.to_string())).await.unwrap();
        }
        within(client.disconnect()).await;

        let mut events = events.into_receiver();
        let mut count = 0;
        let end = loop {
            match events.try_recv() {
                Ok(event) => {
                    event.unwrap();
                    count += 1;
                }
                Err(end) => break end,
            }
        };

        assert_eq!(end, TryRecvError::Disconnected, "iteration {iteration}");
        assert_eq!(count, REQUESTS, "iteration {iteration}");
    }
}

const PENDING: usize = 20;

/// Reads all [`PENDING`] requests and answers only the first half of them
async fn answer_half(socket: &mut common::Socket) {
    let mut requests = Vec::with_capacity(PENDING);

    for _ in 0..PENDING {
        requests.push(next_request(socket).await.unwrap());
    }

    for request in requests.iter().take(PENDING / 2) {
        respond(socket, &request.corr_id, &request.cmd).await;
    }
}

async fn send_until_connection_ends(url: &str) -> (Vec<Result<String>>, RawEventQueue) {
    let (client, events): (RawClient, _) = connect(url).await.unwrap();
    let sends = (0..PENDING).map(|i| client.send(i.to_string()));
    let results = within(join_all(sends)).await;

    within(client.clone().disconnect()).await;

    (results, events)
}

async fn assert_error_then_closed(mut events: RawEventQueue) {
    assert!(within(events.next_event()).await.unwrap().is_err());
    assert!(within(events.next_event()).await.is_none());
}

/// A `send` enqueues its request on the first poll
async fn enqueue<F: Future>(sends: &mut [Pin<Box<F>>]) {
    for send in sends {
        let first_poll = poll_fn(|cx| Poll::Ready(send.as_mut().poll(cx))).await;
        assert!(first_poll.is_pending());
    }
}
