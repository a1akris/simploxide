//! Runs `SimplexCli` against a stub shell script instead of the real `simplex-chat`

#![cfg(all(feature = "cli", target_os = "linux"))]

use simploxide_ws_core::cli::SimplexCli;

use std::{
    os::unix::fs::PermissionsExt as _,
    path::PathBuf,
    sync::{Mutex, Once},
    time::{Duration, Instant},
};

/// The scenario is selected by the file name of the database prefix
const STUB: &str = r#"#!/bin/sh
if [ "$1" = "--version" ]; then
    echo "SimpleX Chat {VERSION}"
    exit 0
fi

echo $$ > "$2.pid"

case "$(basename "$2")" in
    sleeps)
        exec sleep 30
        ;;
    logs)
        echo "at launch" >&2
        printf 'invalid \377 utf8\n' >&2
        sleep 3
        echo "after launch" >&2
        exec sleep 30
        ;;
    wrapper)
        sleep 10
        :
        ;;
    fails)
        printf 'fatal: \377 boom\n' >&2
        exit 3
        ;;
    fails-with-child)
        sleep 10 &
        echo "fatal: boom" >&2
        exit 3
        ;;
esac
"#;

struct Logs(Mutex<Vec<String>>);

impl log::Log for Logs {
    fn enabled(&self, _: &log::Metadata) -> bool {
        true
    }

    fn log(&self, record: &log::Record) {
        if record.target() == "simplex_chat" {
            self.0.lock().unwrap().push(record.args().to_string());
        }
    }

    fn flush(&self) {}
}

static LOGS: Logs = Logs(Mutex::new(Vec::new()));

/// Installs the stub into the working directory and returns the database prefix for the `scenario`
fn setup(scenario: &str) -> String {
    static SETUP: Once = Once::new();
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("cli-stub");

    SETUP.call_once(|| {
        std::fs::create_dir_all(&dir).unwrap();

        let stub = dir.join("simplex-chat");
        let version = simploxide_core::MIN_SUPPORTED_VERSION.to_string();
        std::fs::write(&stub, STUB.replace("{VERSION}", &version)).unwrap();
        std::fs::set_permissions(&stub, std::fs::Permissions::from_mode(0o755)).unwrap();
        std::env::set_current_dir(&dir).unwrap();

        log::set_logger(&LOGS).unwrap();
        log::set_max_level(log::LevelFilter::Trace);
    });

    let _ = std::fs::remove_file(dir.join(format!("{scenario}.pid")));
    dir.join(scenario).into_os_string().into_string().unwrap()
}

fn pid(db_prefix: &str) -> u32 {
    std::fs::read_to_string(format!("{db_prefix}.pid"))
        .unwrap()
        .trim()
        .parse()
        .unwrap()
}

fn is_running(pid: u32) -> bool {
    std::fs::read_to_string(format!("/proc/{pid}/stat"))
        .is_ok_and(|stat| !stat.rsplit(')').next().unwrap().trim().starts_with('Z'))
}

async fn wait_until_gone(pid: u32) {
    let started = Instant::now();

    while is_running(pid) {
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "Process {pid} is still running"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

async fn spawn(db_prefix: &str) -> std::io::Result<SimplexCli> {
    SimplexCli::builder("Bot", 5225)
        .db_prefix(db_prefix)
        .spawn()
        .await
}

#[tokio::test]
async fn cancelled_spawn_leaves_no_process() {
    let db = setup("sleeps");

    let spawned = tokio::time::timeout(Duration::from_millis(500), spawn(&db)).await;

    assert!(spawned.is_err());
    wait_until_gone(pid(&db)).await;
}

#[tokio::test]
async fn stderr_is_forwarded_to_log() {
    let db = setup("logs");
    let mut cli = spawn(&db).await.unwrap();

    tokio::time::sleep(Duration::from_secs(2)).await;
    cli.kill().await.unwrap();

    assert_eq!(
        *LOGS.0.lock().unwrap(),
        ["at launch", "invalid \u{fffd} utf8", "after launch"]
    );
    wait_until_gone(pid(&db)).await;
}

#[tokio::test]
async fn kill_returns_even_if_the_stderr_pipe_stays_open() {
    let db = setup("wrapper");
    let mut cli = spawn(&db).await.unwrap();

    let started = Instant::now();
    cli.kill().await.unwrap();

    assert!(started.elapsed() < Duration::from_secs(3));
}

#[tokio::test]
async fn early_exit_error_includes_stderr() {
    let db = setup("fails");

    let error = spawn(&db).await.err().unwrap();

    assert!(
        error.to_string().contains("fatal: \u{fffd} boom"),
        "{error}"
    );
}

#[tokio::test]
async fn early_exit_is_reported_even_if_the_stderr_pipe_stays_open() {
    let db = setup("fails-with-child");

    let error = tokio::time::timeout(Duration::from_secs(5), spawn(&db))
        .await
        .expect("The spawn hung")
        .err()
        .unwrap();

    assert!(error.to_string().contains("fatal: boom"), "{error}");
}
