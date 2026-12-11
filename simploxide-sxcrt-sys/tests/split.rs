use serde_json::Value;

use simploxide_sxcrt_sys::{MigrationConfirmation, QueueSize, SimpleXChat};

use std::{num::NonZeroU16, sync::mpsc, thread, time::Duration};

const DEADLINE: Duration = Duration::from_secs(120);
const RECV_WAIT: Duration = Duration::from_millis(300);
const DEBUG_EVENT: &str = r#"/debug event {"type":"chatSuspended"}"#;

#[test]
fn events_are_received_while_commands_run() {
    // More than the default queue holds
    const EVENTS: usize = 5000;

    with_deadline(|| {
        let mut chat = open("events", QueueSize::DEFAULT);
        start(&mut chat);
        let (mut commands, mut events) = chat.split();

        let sender = thread::spawn(move || {
            for _ in 0..EVENTS {
                let output = commands.send_cmd(DEBUG_EVENT.to_owned()).unwrap();
                assert_eq!(result_type(&output), "cmdOk", "{output}");
            }

            drop(commands);
            simploxide_sxcrt_sys::thread_done();
        });

        let mut received = 0;
        while received < EVENTS {
            let sent_all = sender.is_finished();
            let output = events.recv_msg_wait(RECV_WAIT).unwrap();

            if output.is_empty() {
                if sent_all {
                    break;
                }
            } else if result_type(&output) == "chatSuspended" {
                received += 1;
            }
        }

        sender.join().unwrap();
        assert_eq!(received, EVENTS);
    });
}

#[test]
fn the_last_handle_closes_the_chat() {
    with_deadline(|| {
        let mut chat = open("commands_closed_first", QueueSize::DEFAULT);
        start(&mut chat);
        let (commands, mut events) = chat.split();

        thread::spawn(move || assert!(commands.close().is_none()))
            .join()
            .unwrap();

        events.recv_msg_wait(RECV_WAIT).unwrap();
        events.close().unwrap().unwrap();

        let mut chat = open("events_closed_first", QueueSize::DEFAULT);
        start(&mut chat);
        let (mut commands, events) = chat.split();

        thread::spawn(move || assert!(events.close().is_none()))
            .join()
            .unwrap();

        let output = commands.send_cmd("/v".to_owned()).unwrap();
        assert_eq!(result_type(&output), "versionInfo", "{output}");
        commands.close().unwrap().unwrap();

        open("unsplit", QueueSize::DEFAULT).close().unwrap();
    });
}

#[test]
fn a_full_event_queue_does_not_block_drop() {
    const SIZE: u16 = 64;

    with_deadline(|| {
        for (name, events_first) in [("full_events_first", true), ("full_commands_first", false)] {
            let mut chat = open(name, QueueSize(NonZeroU16::new(SIZE).unwrap()));
            start(&mut chat);

            while !chat.recv_msg_wait(RECV_WAIT).unwrap().is_empty() {}

            for _ in 0..SIZE {
                let output = chat.send_cmd(DEBUG_EVENT.to_owned()).unwrap();
                assert_eq!(result_type(&output), "cmdOk", "{output}");
            }

            let (commands, events) = chat.split();
            eprintln!("{name}: the queue is full, dropping the handles");

            if events_first {
                drop(events);
                drop(commands);
            } else {
                drop(commands);
                drop(events);
            }
        }
    });
}

fn with_deadline(test: impl 'static + Send + FnOnce()) {
    let (done, finished) = mpsc::channel();

    thread::spawn(move || {
        test();
        done.send(()).unwrap();
    });

    finished
        .recv_timeout(DEADLINE)
        .expect("the test panicked or hung");
}

fn open(name: &str, queue_size: QueueSize) -> SimpleXChat {
    let dir = format!("./test_db/split/{name}");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    SimpleXChat::init_with_queue_size(
        format!("{dir}/db"),
        "split".to_owned(),
        MigrationConfirmation::YesUp,
        queue_size,
    )
    .unwrap()
}

fn start(chat: &mut SimpleXChat) {
    let output = chat.send_cmd("/create user Test".to_owned()).unwrap();
    assert_eq!(result_type(&output), "activeUser", "{output}");

    let output = chat.send_cmd("/_start".to_owned()).unwrap();
    assert_eq!(result_type(&output), "chatStarted", "{output}");
}

fn result_type(output: &str) -> String {
    let json: Value = serde_json::from_str(output).unwrap();
    json["result"]["type"]
        .as_str()
        .unwrap_or_default()
        .to_owned()
}
