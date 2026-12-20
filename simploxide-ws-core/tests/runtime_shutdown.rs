//! Lives in its own binary because it counts panics through the process-wide panic hook

mod common;

use simploxide_ws_core::{connect, tungstenite};
use tokio::runtime::{Builder, Runtime};

use common::{accept, bind, echo, next_request, serve};

use std::{
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
        mpsc,
    },
    time::Duration,
};

fn runtime(workers: usize) -> Runtime {
    Builder::new_multi_thread()
        .worker_threads(workers)
        .enable_all()
        .build()
        .unwrap()
}

#[test]
fn runtime_shutdown_with_busy_connections_does_not_panic() {
    let panics = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&panics);
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        counter.fetch_add(1, Ordering::SeqCst);
        default_hook(info);
    }));

    let server = runtime(4);
    let (listener, url) = server.block_on(bind());
    server.spawn(async move {
        loop {
            tokio::spawn(echo(accept(&listener).await));
        }
    });

    for _ in 0..200 {
        let client_runtime = runtime(8);

        client_runtime.block_on(async {
            for _ in 0..8 {
                let (client, _) = connect(&url).await.unwrap();

                tokio::spawn(async move { while client.send("ping".to_owned()).await.is_ok() {} });
            }

            tokio::time::sleep(Duration::from_millis(5)).await;
        });

        drop(client_runtime);
    }

    assert_eq!(panics.load(Ordering::SeqCst), 0);
}

#[test]
fn send_from_another_runtime_gets_an_error_when_the_owner_shuts_down() {
    let server = runtime(1);
    let (request_tx, request_received) = mpsc::channel();

    let (url, _server) = server.block_on(serve(|mut socket| async move {
        while next_request(&mut socket).await.is_some() {
            request_tx.send(()).unwrap();
        }
    }));

    let owner = runtime(2);
    let (client, _events) = owner.block_on(connect(&url)).unwrap();

    let sender = std::thread::spawn(move || {
        runtime(1).block_on(async {
            tokio::time::timeout(Duration::from_secs(30), client.send("ping".to_owned()))
                .await
                .expect("The send hung")
        })
    });

    request_received
        .recv_timeout(Duration::from_secs(30))
        .unwrap();
    drop(owner);

    let error = sender.join().expect("The send panicked").unwrap_err();
    assert!(
        matches!(*error, tungstenite::Error::ConnectionClosed),
        "{error}"
    );
}
