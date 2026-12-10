//! Smoke tests for `WorkerPool` / `WorkerHandle`.
//!
//! No test in this file may call `simploxide_ffi_core::init` or `init_with_config`: the
//! `pool_only_programs_never_create_the_global_thread` test relies on the global worker thread
//! never being created in this process.

use simploxide_ffi_core::{
    CallError, DbOpts, DefaultUser, InitError, RawClient, RawEventQueue, SysCallError,
    WorkerConfig, WorkerHandle, WorkerPool,
};

use std::{path::PathBuf, time::Duration};

fn db_opts(test: &str) -> DbOpts {
    let dir = PathBuf::from("./test_db/pool").join(test);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    DbOpts::unencrypted(dir.join("db"))
}

async fn init_bot(handle: &WorkerHandle, test: &str, name: &str) -> (RawClient, RawEventQueue) {
    handle
        .init(DefaultUser::bot(name), db_opts(&format!("{test}_{name}")))
        .await
        .unwrap()
}

async fn assert_user_name(client: &RawClient, name: &str) {
    let output = client.send("/users".to_owned()).await.unwrap();
    let json: serde_json::Value = serde_json::from_str(&output).unwrap();

    assert_eq!(
        json["result"]["users"][0]["user"]["localDisplayName"].as_str(),
        Some(name)
    );
}

#[cfg(target_os = "linux")]
fn thread_names() -> Vec<String> {
    std::fs::read_dir("/proc/self/task")
        .unwrap()
        .filter_map(|task| std::fs::read_to_string(task.unwrap().path().join("comm")).ok())
        .map(|name| name.trim().to_owned())
        .collect()
}

#[tokio::test]
async fn dedicated_threads_serve_independent_instances() {
    let mut pool = WorkerPool::new();
    let first = pool.spawn(WorkerConfig::new()).unwrap();
    let second = pool.spawn(WorkerConfig::new()).unwrap();

    let (first_client, _first_events) = init_bot(&first, "independent", "First").await;
    let (second_client, _second_events) = init_bot(&second, "independent", "Second").await;

    let version = first_client.version().await.unwrap();
    assert!(version.is_supported());

    assert_user_name(&first_client, "First").await;
    assert_user_name(&second_client, "Second").await;

    // Disconnecting one instance must not affect the other, even on the same thread
    first_client.disconnect().await;
    assert_user_name(&second_client, "Second").await;
    second_client.disconnect().await;
}

#[tokio::test]
async fn instances_on_one_dedicated_thread_are_isolated() {
    let mut pool = WorkerPool::new();
    let handle = pool.spawn(WorkerConfig::new()).unwrap();

    let (first_client, _first_events) = init_bot(&handle, "shared", "First").await;
    let (second_client, _second_events) = init_bot(&handle, "shared", "Second").await;

    assert_user_name(&first_client, "First").await;
    assert_user_name(&second_client, "Second").await;

    first_client.disconnect().await;
    assert_user_name(&second_client, "Second").await;
    second_client.disconnect().await;
}

#[tokio::test]
async fn max_instances_is_enforced_per_thread() {
    let mut pool = WorkerPool::new();
    let full = pool.spawn(WorkerConfig::new().max_instances(1)).unwrap();
    let spare = pool.spawn(WorkerConfig::new().max_instances(1)).unwrap();

    let (occupant, _occupant_events) = init_bot(&full, "capacity", "Occupant").await;

    let rejected = full
        .init(DefaultUser::bot("Rejected"), db_opts("capacity_Rejected"))
        .await;

    assert!(matches!(rejected.err(), Some(InitError::InstanceLimit)));

    let (neighbour, _neighbour_events) = init_bot(&spare, "capacity", "Neighbour").await;

    assert_user_name(&occupant, "Occupant").await;
    assert_user_name(&neighbour, "Neighbour").await;

    occupant.disconnect().await;
    neighbour.disconnect().await;
}

#[tokio::test]
async fn commands_after_disconnect_report_disconnected() {
    let mut pool = WorkerPool::new();
    let handle = pool.spawn(WorkerConfig::new()).unwrap();

    let (client, _events) = init_bot(&handle, "disconnected", "Gone").await;
    let cloned = client.clone();
    client.disconnect().await;

    let error = cloned.send("/users".to_owned()).await.unwrap_err();
    assert!(matches!(*error, CallError::Disconnected));
}

#[tokio::test]
async fn ffi_errors_are_nested_under_sys() {
    let mut pool = WorkerPool::new();
    let handle = pool.spawn(WorkerConfig::new()).unwrap();

    let (client, _events) = init_bot(&handle, "sys_error", "Sys").await;

    let error = client.send("/users\0".to_owned()).await.unwrap_err();
    assert!(matches!(
        *error,
        CallError::Sys(SysCallError::NullByteInput(_))
    ));

    // The instance survives a rejected command
    assert_user_name(&client, "Sys").await;
    client.disconnect().await;
}

#[tokio::test]
async fn too_long_input_is_rejected() {
    let mut pool = WorkerPool::new();
    let handle = pool.spawn(WorkerConfig::new()).unwrap();

    let rejected = handle
        .init(DefaultUser::bot("x".repeat(81)), db_opts("too_long"))
        .await;

    assert!(matches!(rejected.err(), Some(InitError::InputTooLong)));
}

#[test]
fn thread_name_with_a_null_byte_is_an_error() {
    let mut pool = WorkerPool::new();
    let error = pool
        .spawn(WorkerConfig::new().name("bad\0name"))
        .err()
        .unwrap();

    assert_eq!(error.kind(), std::io::ErrorKind::InvalidInput);
    assert!(pool.join().is_empty());
}

#[test]
fn unbounded_max_instances_does_not_kill_the_thread() {
    let mut pool = WorkerPool::new();
    let handle = pool
        .spawn(WorkerConfig::new().max_instances(usize::MAX))
        .unwrap();
    drop(handle);

    assert!(pool.join().into_iter().all(|result| result.is_ok()));
}

#[tokio::test]
async fn freed_capacity_is_reusable() {
    let mut pool = WorkerPool::new();
    let handle = pool.spawn(WorkerConfig::new().max_instances(1)).unwrap();

    let (first, _first_events) = init_bot(&handle, "reuse", "First").await;
    first.disconnect().await;

    let (second, _second_events) = init_bot(&handle, "reuse", "Second").await;
    assert_user_name(&second, "Second").await;
    second.disconnect().await;
}

#[tokio::test]
async fn join_waits_until_all_clients_are_gone() {
    let mut pool = WorkerPool::new();
    let handle = pool.spawn(WorkerConfig::new()).unwrap();

    let (client, mut events) = init_bot(&handle, "join", "Joined").await;
    drop(handle);

    let mut join = tokio::task::spawn_blocking(move || pool.join());

    // The thread still serves a live client so the join must not complete
    assert!(
        tokio::time::timeout(Duration::from_millis(500), &mut join)
            .await
            .is_err()
    );

    assert_user_name(&client, "Joined").await;
    client.disconnect().await;

    // The event queue closes after the disconnect
    while events.next_event().await.is_some() {}

    let results = tokio::time::timeout(Duration::from_secs(10), join)
        .await
        .expect("The worker thread must exit once all clients are gone")
        .unwrap();

    assert_eq!(results.len(), 1);
    assert!(results.into_iter().all(|result| result.is_ok()));
}

#[tokio::test]
async fn join_returns_one_result_per_thread() {
    let mut pool = WorkerPool::new();
    let first = pool.spawn(WorkerConfig::new()).unwrap();
    let second = pool.spawn(WorkerConfig::new()).unwrap();
    drop((first, second));

    let results = tokio::time::timeout(
        Duration::from_secs(10),
        tokio::task::spawn_blocking(move || pool.join()),
    )
    .await
    .expect("Idle threads without handles must exit")
    .unwrap();

    assert_eq!(results.len(), 2);
    assert!(results.into_iter().all(|result| result.is_ok()));
}

#[tokio::test]
async fn dropping_the_pool_detaches_threads() {
    let mut pool = WorkerPool::new();
    let handle = pool.spawn(WorkerConfig::new()).unwrap();
    drop(pool);

    let (client, _events) = init_bot(&handle, "detach", "Detached").await;
    assert_user_name(&client, "Detached").await;
    client.disconnect().await;
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn pool_only_programs_never_create_the_global_thread() {
    let mut pool = WorkerPool::new();
    let handle = pool.spawn(WorkerConfig::new()).unwrap();

    let (client, _events) = init_bot(&handle, "no_global", "NoGlobal").await;
    assert_user_name(&client, "NoGlobal").await;

    assert!(
        !thread_names().iter().any(|name| name == "sx-worker-globa"),
        "The global worker thread was created"
    );

    client.disconnect().await;
}

struct Latencies {
    worst: Duration,
    median: Duration,
    probes: usize,
    load: Duration,
}

impl std::fmt::Display for Latencies {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "worst {:?}, median {:?} over {} probes, load took {:?}",
            self.worst, self.median, self.probes, self.load
        )
    }
}

/// Puts one instance under load and measures how long another one takes to answer meanwhile
async fn latencies_under_load(busy: &WorkerHandle, calm: &WorkerHandle, test: &str) -> Latencies {
    let (busy_client, _busy_events) = init_bot(busy, test, "Busy").await;
    let (calm_client, _calm_events) = init_bot(calm, test, "Calm").await;

    let load_started = std::time::Instant::now();
    let load = tokio::spawn({
        let busy_client = busy_client.clone();
        async move {
            for _ in 0..200 {
                busy_client.send("/ad".to_owned()).await.unwrap();
                busy_client.send("/da".to_owned()).await.unwrap();
            }
        }
    });

    let mut probes = Vec::new();

    while !load.is_finished() {
        let started = std::time::Instant::now();
        calm_client.send("/users".to_owned()).await.unwrap();
        probes.push(started.elapsed());

        tokio::time::sleep(Duration::from_millis(20)).await;
    }

    load.await.unwrap();
    let load = load_started.elapsed();

    busy_client.disconnect().await;
    calm_client.disconnect().await;

    probes.sort();

    Latencies {
        worst: *probes.last().unwrap(),
        median: probes[probes.len() / 2],
        probes: probes.len(),
        load,
    }
}

// The two tests below are timing based, run them manually and one at a time so they don't skew
// each other: `cargo test --test worker_pool -- --ignored --nocapture --test-threads=1`

/// A busy instance on one dedicated thread must not noticeably delay an instance on another one.
#[tokio::test]
#[ignore]
async fn busy_thread_does_not_delay_another_thread() {
    let mut pool = WorkerPool::new();
    let busy = pool.spawn(WorkerConfig::new()).unwrap();
    let calm = pool.spawn(WorkerConfig::new()).unwrap();

    let latencies = latencies_under_load(&busy, &calm, "separate_threads").await;

    println!("Separate threads: {latencies}");
    assert!(latencies.worst < Duration::from_secs(2));
}

/// The baseline for the test above, only reports the latencies of two instances sharing a thread.
#[tokio::test]
#[ignore]
async fn busy_instance_on_the_same_thread() {
    let mut pool = WorkerPool::new();
    let shared = pool.spawn(WorkerConfig::new()).unwrap();

    let latencies = latencies_under_load(&shared, &shared, "same_thread").await;

    println!("Same thread: {latencies}");
}
