use serde_json::Value;

use simploxide_ffi_core::{DbOpts, DefaultUser, WorkerConfig, WorkerPool};

use std::time::Duration;

const DEADLINE: Duration = Duration::from_secs(60);
const DEBUG_EVENT: &str = r#"/debug event {"type":"chatSuspended"}"#;
// More than the event queue of a chat instance holds
const EVENTS: usize = 5000;

/// Every command here produces an event while the worker receives as few of them per visit as it
/// can. Commands must keep completing anyway.
#[tokio::test]
async fn a_full_event_queue_does_not_block_commands() {
    let dir = "./test_db/deadlock";
    let _ = std::fs::remove_dir_all(dir);
    std::fs::create_dir_all(dir).unwrap();

    let mut pool = WorkerPool::new();
    let handle = pool
        .spawn(WorkerConfig::new().max_events_per_iter(0))
        .unwrap();

    let (client, mut events) = handle
        .init(
            DefaultUser::bot("Deadlock"),
            DbOpts::unencrypted(format!("{dir}/db")),
        )
        .await
        .unwrap();

    let mut completed = 0;
    let all_completed = tokio::time::timeout(DEADLINE, async {
        for _ in 0..EVENTS {
            let output = client.send(DEBUG_EVENT.to_owned()).await.unwrap();
            assert_eq!(result_type(&output), "cmdOk", "{output}");
            completed += 1;
        }
    })
    .await;

    assert!(
        all_completed.is_ok(),
        "Commands are stuck after {completed} of {EVENTS}"
    );

    client.disconnect().await;

    let mut received = 0;
    while let Some(event) = events.next_event().await {
        if result_type(&event.unwrap()) == "chatSuspended" {
            received += 1;
        }
    }

    assert_eq!(received, EVENTS);
}

#[tokio::test]
async fn a_large_command_backlog_is_completed() {
    let dir = "./test_db/deadlock_backlog";
    let _ = std::fs::remove_dir_all(dir);
    std::fs::create_dir_all(dir).unwrap();

    let mut pool = WorkerPool::new();
    let handle = pool.spawn(WorkerConfig::new()).unwrap();

    let (client, mut events) = handle
        .init(
            DefaultUser::bot("Backlog"),
            DbOpts::unencrypted(format!("{dir}/db")),
        )
        .await
        .unwrap();

    let mut commands = tokio::task::JoinSet::new();
    for _ in 0..EVENTS {
        let client = client.clone();
        commands.spawn(async move { client.send(DEBUG_EVENT.to_owned()).await.unwrap() });
    }

    let all_completed = tokio::time::timeout(DEADLINE, async {
        while let Some(output) = commands.join_next().await {
            assert_eq!(result_type(&output.unwrap()), "cmdOk");
        }

        let mut received = 0;
        while received < EVENTS {
            let event = events.next_event().await.unwrap().unwrap();
            if result_type(&event) == "chatSuspended" {
                received += 1;
            }
        }
    })
    .await;

    assert!(all_completed.is_ok(), "The backlog is not being processed");
    client.disconnect().await;
}

fn result_type(output: &str) -> String {
    let json: Value = serde_json::from_str(output).unwrap();
    json["result"]["type"]
        .as_str()
        .unwrap_or_default()
        .to_owned()
}
