//! The backends that run the tests against a real SimpleX

use serde_json::Value;

use crate::{EventParser, EventStream, client_api::ClientApi};

/// An own instance of SimpleX for each test
pub trait Backend {
    /// The directory of the databases, so that the backends never share one
    const NAME: &'static str;

    type Client: 'static + Clone + Send + ClientApi<Error: 'static + Send>;
    type Event: 'static + Send + EventParser<Error: std::fmt::Debug>;

    /// Start an instance with the database in `dir`. A new database gets a default user named `user`
    fn open(
        dir: &str,
        user: &str,
    ) -> impl Future<Output = (Self::Client, EventStream<Self::Event>)>;

    /// Stop the instance and wait until its database can be opened again
    fn close(client: Self::Client) -> impl Future<Output = ()>;

    /// A made-up message as SimpleX would send it
    fn message(content: Value) -> String;

    /// A made-up event
    fn event(content: Value) -> Self::Event;
}

#[cfg(feature = "ffi")]
pub struct Ffi;

#[cfg(feature = "ffi")]
impl Backend for Ffi {
    const NAME: &'static str = "ffi";

    type Client = crate::ffi::Client;
    type Event = crate::ffi::EventResult;

    async fn open(dir: &str, user: &str) -> (Self::Client, EventStream<Self::Event>) {
        use crate::ffi::{DbOpts, DefaultUser, WorkerConfig, init_with_config};

        // All tests share the global worker, whose default limit they would exceed
        let worker = WorkerConfig::new().max_instances(64);
        let db = DbOpts::unencrypted(format!("{dir}/db"));

        init_with_config(DefaultUser::bot(user), db, worker)
            .await
            .unwrap()
    }

    async fn close(client: Self::Client) {
        client.disconnect().await;
    }

    fn message(content: Value) -> String {
        serde_json::json!({ "result": content }).to_string()
    }

    fn event(content: Value) -> Self::Event {
        Ok(Self::message(content))
    }
}

/// Runs a `simplex-chat` process for each instance. It has to be in the `PATH`
#[cfg(feature = "cli")]
pub struct Ws;

#[cfg(feature = "cli")]
impl Backend for Ws {
    const NAME: &'static str = "ws";

    type Client = cli::Client;
    type Event = crate::ws::EventResult;

    fn open(
        dir: &str,
        user: &str,
    ) -> impl Future<Output = (Self::Client, EventStream<Self::Event>)> {
        cli::Client::launch(dir, user)
    }

    fn close(client: Self::Client) -> impl Future<Output = ()> {
        client.close()
    }

    fn message(content: Value) -> String {
        serde_json::json!({ "resp": content }).to_string()
    }

    fn event(content: Value) -> Self::Event {
        Ok(Self::message(content))
    }
}

#[cfg(feature = "cli")]
mod cli {
    use serde::Deserialize;
    use tokio::sync::{Mutex, Semaphore, SemaphorePermit};

    use crate::{
        client_api::ClientApi,
        ws::{self, cli::SimplexCli},
    };

    use std::{net::TcpListener, sync::Arc, time::Duration};

    const MAX_PROCESSES: usize = 4;
    const CONNECTION_ATTEMPTS: usize = 100;
    const CONNECTION_RETRY_DELAY: Duration = Duration::from_millis(100);

    static PROCESSES: Semaphore = Semaphore::const_new(MAX_PROCESSES);

    /// Kills its process when the last clone is dropped
    #[derive(Clone)]
    pub struct Client {
        client: ws::Client,
        process: Arc<Process>,
    }

    struct Process {
        cli: Mutex<SimplexCli>,
        _permit: SemaphorePermit<'static>,
    }

    impl Client {
        pub async fn launch(dir: &str, user: &str) -> (Self, ws::EventStream) {
            let permit = PROCESSES.acquire().await.unwrap();
            let port = free_port();
            let cli = SimplexCli::builder(user, port)
                .db_prefix(format!("{dir}/db"))
                .spawn()
                .await
                .expect("simplex-chat didn't start");

            let url = format!("ws://127.0.0.1:{port}");
            let (client, events) =
                ws::retry_connect(url, CONNECTION_RETRY_DELAY, CONNECTION_ATTEMPTS)
                    .await
                    .unwrap();
            let process = Arc::new(Process {
                cli: Mutex::new(cli),
                _permit: permit,
            });

            (Self { client, process }, events)
        }

        pub async fn close(self) {
            self.client.disconnect().await;
            self.process.cli.lock().await.kill().await.unwrap();
        }
    }

    impl ClientApi for Client {
        type ResponseShape<'de, T: 'de + Deserialize<'de>> =
            <ws::Client as ClientApi>::ResponseShape<'de, T>;
        type Error = ws::ClientError;

        fn send_raw(
            &self,
            command: String,
        ) -> impl Future<Output = Result<String, Self::Error>> + Send {
            self.client.send_raw(command)
        }
    }

    fn free_port() -> u16 {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.local_addr().unwrap().port()
    }
}
