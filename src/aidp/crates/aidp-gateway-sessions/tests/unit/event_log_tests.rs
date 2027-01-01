use super::*;
use aidp_gateway_base::store::{read_jsonl, read_jsonl_page};
use aidp_testkit::temp_workspace::TempWorkspace;
use serde_json::json;

const EVENTS: usize = 500;

fn log_in(workspace: &TempWorkspace) -> (EventLog, PathBuf) {
    let path = workspace.child("s1.events.jsonl");
    (EventLog::new(path.clone()), path)
}

#[test]
fn five_hundred_events_open_the_file_once_and_write_it_in_blocks() {
    let workspace = TempWorkspace::new("event-log-blocks");
    let (mut log, path) = log_in(&workspace);
    for index in 0..EVENTS {
        log.append(&json!({ "n": index }), false);
    }
    let (opens, writes) = log.counts();
    assert_eq!(opens, 1);
    assert_eq!(writes as usize, EVENTS / EVENT_FLUSH_COUNT);
    log.flush();
    assert_eq!(log.counts().1 as usize, EVENTS / EVENT_FLUSH_COUNT + 1);
    assert_eq!(read_jsonl::<Value>(&path).len(), EVENTS);
}

#[test]
fn a_flushing_event_reaches_the_file_at_once_and_a_closed_log_reopens_on_the_next_event() {
    let workspace = TempWorkspace::new("event-log-flush");
    let (mut log, path) = log_in(&workspace);
    log.append(&json!({ "n": 0 }), false);
    assert!(read_jsonl::<Value>(&path).is_empty());
    log.append(&json!({ "n": 1 }), true);
    assert_eq!(read_jsonl::<Value>(&path).len(), 2);
    log.append(&json!({ "n": 2 }), false);
    log.close();
    assert_eq!(read_jsonl::<Value>(&path).len(), 3);
    log.append(&json!({ "n": 3 }), true);
    assert_eq!(log.counts().0, 2);
    assert_eq!(read_jsonl::<Value>(&path).len(), 4);
}

#[test]
fn dropping_the_log_writes_what_is_buffered() {
    let workspace = TempWorkspace::new("event-log-drop");
    let (mut log, path) = log_in(&workspace);
    log.append(&json!({ "n": 0 }), false);
    drop(log);
    assert_eq!(read_jsonl::<Value>(&path).len(), 1);
}

#[test]
fn a_crash_truncated_last_line_is_ignored_by_both_readers() {
    let workspace = TempWorkspace::new("event-log-truncated");
    let path = workspace.child("s1.events.jsonl");
    std::fs::write(&path, "{\"n\":1}\n{\"n\":2}\n{\"n\":3").unwrap();
    assert_eq!(read_jsonl::<Value>(&path).len(), 2);
    let page = read_jsonl_page::<Value>(&path, None, 0, 10);
    assert_eq!((page.items.len(), page.lines), (2, 2));
}
