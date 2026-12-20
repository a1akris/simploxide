//! An in-process websocket server that speaks the SimpleX CLI request/response framing

#![allow(dead_code)]

use futures::{SinkExt as _, StreamExt as _};
use serde_json::{Value, json};
use tokio::{
    net::{TcpListener, TcpStream},
    task::JoinHandle,
};
use tokio_tungstenite::{WebSocketStream, accept_async, tungstenite::Message};

use std::{future::Future, time::Duration};

pub type Socket = WebSocketStream<TcpStream>;

pub struct Request {
    pub corr_id: String,
    pub cmd: String,
}

pub async fn bind() -> (TcpListener, String) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("ws://{}", listener.local_addr().unwrap());

    (listener, url)
}

pub async fn accept(listener: &TcpListener) -> Socket {
    let (stream, _) = listener.accept().await.unwrap();
    stream.set_nodelay(true).unwrap();
    accept_async(stream).await.unwrap()
}

/// Serves a single connection with the `handler`
pub async fn serve<F, Fut>(handler: F) -> (String, JoinHandle<Fut::Output>)
where
    F: 'static + Send + FnOnce(Socket) -> Fut,
    Fut: 'static + Send + Future,
    Fut::Output: 'static + Send,
{
    let (listener, url) = bind().await;
    let server = tokio::spawn(async move { handler(accept(&listener).await).await });

    (url, server)
}

pub async fn next_request(socket: &mut Socket) -> Option<Request> {
    loop {
        match socket.next().await? {
            Ok(Message::Text(text)) => {
                let value: Value = serde_json::from_str(&text).unwrap();

                return Some(Request {
                    corr_id: value["corrId"].as_str().unwrap().to_owned(),
                    cmd: value["cmd"].as_str().unwrap().to_owned(),
                });
            }
            Ok(_) => continue,
            Err(_) => return None,
        }
    }
}

pub async fn send_json(socket: &mut Socket, value: Value) -> bool {
    socket.send(Message::text(value.to_string())).await.is_ok()
}

pub async fn respond(socket: &mut Socket, corr_id: &str, body: &str) -> bool {
    send_json(socket, json!({ "corrId": corr_id, "resp": body })).await
}

/// Responds to every request with its own command. Returns all received commands
pub async fn echo(mut socket: Socket) -> Vec<String> {
    let mut received = Vec::new();

    while let Some(request) = next_request(&mut socket).await {
        respond(&mut socket, &request.corr_id, &request.cmd).await;
        received.push(request.cmd);
    }

    received
}

pub fn body(response: &str) -> String {
    let value: Value = serde_json::from_str(response).unwrap();
    value["resp"].as_str().unwrap().to_owned()
}

pub async fn within<F: Future>(future: F) -> F::Output {
    tokio::time::timeout(Duration::from_secs(60), future)
        .await
        .expect("The future hung")
}
