use super::*;
use std::fs;

const PROJECT: &str = "C:\\CODE\\alpha";

fn config(home: &std::path::Path) -> std::path::PathBuf {
    home.join(".claude")
}

fn write(home: &Path, id: &str, lines: &[Value]) {
    let dir = slug_dir(&config(home), PROJECT);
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
    let events = history(&config(home.path()), PROJECT, "s1").unwrap();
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
    let events = history(&config(home.path()), PROJECT, "s2").unwrap();
    assert_eq!(events.len(), MAX_EVENTS);
    assert_eq!(events[MAX_EVENTS - 2]["text"], "m2499");
    assert!(history(&config(home.path()), PROJECT, "missing").is_err());
    assert!(history(&config(home.path()), PROJECT, "../x").is_err());
}
