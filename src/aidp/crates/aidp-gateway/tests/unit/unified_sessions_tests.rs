use super::*;
use serde_json::json;

fn file(id: &str, cwd: &str, modified: &str) -> (String, ExternalSessionSummary) {
    (
        "claude".to_string(),
        ExternalSessionSummary {
            id: id.to_string(),
            cwd: cwd.to_string(),
            git_branch: None,
            first_prompt: "p".to_string(),
            started: None,
            modified: modified.to_string(),
            entrypoint: "cli".to_string(),
            cost_usd: None,
            model: None,
        },
    )
}

fn record(id: &str, kind: &str, resume: Option<&str>, cwd: &str, started: &str) -> SessionRecord {
    serde_json::from_value(json!({
        "id": id,
        "projectId": "p",
        "projectName": "p",
        "cwd": cwd,
        "engine": "prompt",
        "permissionMode": "default",
        "status": "done",
        "startedAt": started,
        "origin": { "kind": kind },
        "providerSessionId": resume,
        "title": "chat",
    }))
    .unwrap()
}

#[test]
fn chats_join_transcripts_sorted_by_modified_with_plain_paths() {
    let merged = merge(
        vec![file("f1", "C:/a", "2026-01-02")],
        vec![
            record("d1", "studio-chat", Some("c1"), r"\\?\C:\b", "2026-01-03"),
            record("d2", "studio-chat", Some("f1"), "C:/a", "2026-01-04"),
            record("d3", "studio-chat", None, "C:/a", "2026-01-05"),
            record("d4", "flow", Some("c4"), "C:/a", "2026-01-06"),
        ],
        None,
    );
    let ids: Vec<_> = merged.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(ids, ["c1", "f1"]);
    assert_eq!(merged[0].cwd, r"C:\b");
    assert_eq!(merged[0].daemon_id.as_deref(), Some("d1"));
    assert_eq!(merged[1].origin, "external");
}

#[test]
fn origin_filter_selects_one_side() {
    let files = || vec![file("f1", "C:/a", "2026-01-02")];
    let records = || {
        vec![
            record("d1", "studio-chat", None, "C:/a", "2026-01-03"),
            record("d4", "flow", None, "C:/a", "2026-01-06"),
        ]
    };
    let external = merge(files(), records(), Some("external"));
    assert_eq!(external.len(), 1);
    let chats = merge(files(), records(), Some("studio-chat"));
    assert_eq!(chats.len(), 1);
    assert_eq!(chats[0].id, "d1");
    assert!(chats[0].session.is_some());
}
