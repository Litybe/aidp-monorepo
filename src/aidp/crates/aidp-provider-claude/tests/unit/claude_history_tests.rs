use super::*;
use std::fs;

const PROJECT: &str = "C:\\CODE\\alpha";

fn projects(home: &std::path::Path) -> std::path::PathBuf {
    home.join(".claude").join("projects")
}

fn write(home: &Path, id: &str, lines: &[Value]) {
    let dir = slug_dir(&projects(home), PROJECT);
    fs::create_dir_all(&dir).unwrap();
    let body: Vec<String> = lines.iter().map(Value::to_string).collect();
    fs::write(dir.join(format!("{id}.jsonl")), body.join("\n")).unwrap();
}

#[test]
fn transcript_becomes_neutral_events_with_turn_ends() {
    let home = tempfile::tempdir().unwrap();
    write(
        home.path(),
        "s1",
        &[
            json!({"type":"user","timestamp":"2026-01-01T00:00:00Z","message":{"content":"hi"}}),
            json!({"type":"assistant","message":{"content":[
                {"type":"thinking","thinking":"hmm"},
                {"type":"text","text":"hello"},
                {"type":"tool_use","id":"t1","name":"Bash","input":{"command":"ls"}}]}}),
            json!({"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"t1","content":"out"}]}}),
            json!({"type":"assistant","isSidechain":true,"message":{"content":[{"type":"text","text":"side"}]}}),
            json!({"type":"user","message":{"content":"again"}}),
        ],
    );
    let events = history(&projects(home.path()), PROJECT, "s1").unwrap();
    let kinds: Vec<&str> = events.iter().map(|e| e["kind"].as_str().unwrap()).collect();
    assert_eq!(
        kinds,
        [
            "user_message",
            "thinking",
            "text",
            "tool_use",
            "tool_result",
            "turn_end",
            "user_message",
            "turn_end"
        ]
    );
    assert_eq!(events[0]["ts"], 1_767_225_600_000_i64);
    assert_eq!(events[3]["toolUseId"], "t1");
    assert_eq!(events[4]["content"], "out");
}

#[test]
fn history_is_capped_and_rejects_unknown_ids() {
    let home = tempfile::tempdir().unwrap();
    let lines: Vec<Value> = (0..2500)
        .map(|i| json!({"type":"assistant","message":{"content":[{"type":"text","text":format!("m{i}")}]}}))
        .collect();
    write(home.path(), "s2", &lines);
    let events = history(&projects(home.path()), PROJECT, "s2").unwrap();
    assert_eq!(events.len(), MAX_EVENTS);
    assert_eq!(events[MAX_EVENTS - 2]["text"], "m2499");
    assert!(history(&projects(home.path()), PROJECT, "missing").is_err());
    assert!(history(&projects(home.path()), PROJECT, "../x").is_err());
}

#[test]
fn past_events_have_the_shape_of_live_ones() {
    let home = tempfile::tempdir().unwrap();
    write(
        home.path(),
        "s3",
        &[
            json!({"type":"assistant","message":{"content":[{"type":"tool_use","id":"t1","name":"Read","input":{}}]}}),
            json!({"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"t1","content":[
                {"type":"image","source":{"type":"base64","media_type":"image/png","data":"AAAA"}}]}]}}),
        ],
    );
    let events = history(&projects(home.path()), PROJECT, "s3").unwrap();
    assert_eq!(
        events[1]["content"],
        r#"[{"text":"[image]","type":"text"}]"#
    );
    assert_eq!(
        events[2],
        json!({"kind":"turn_end","result":"","subtype":"success","isError":false,"costUsd":null,"durationMs":null})
    );
}

/// Only a missing transcript is "not found": any other failure to open it keeps its cause.
#[test]
fn an_unopenable_transcript_keeps_its_io_error() {
    let home = tempfile::tempdir().unwrap();
    let dir = slug_dir(&projects(home.path()), PROJECT);
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("s3.jsonl");
    #[cfg(windows)]
    fs::create_dir(&file).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(&file, &file).unwrap();
    assert!(matches!(
        history(&projects(home.path()), PROJECT, "s3"),
        Err(AgentError::Io(_))
    ));
}
