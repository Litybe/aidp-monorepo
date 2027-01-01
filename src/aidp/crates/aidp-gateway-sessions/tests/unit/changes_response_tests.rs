use super::*;
use serde_json::json;

#[test]
fn changes_without_optional_parts_keep_their_wire_text() {
    let body = ChangesResponse {
        base_sha_missing: false,
        branch: None,
        cwd: "repo".to_string(),
        deletions: 0,
        files: Vec::new(),
        insertions: 0,
        pr: None,
        session_id: "s-1",
        start_sha: None,
    };
    assert_eq!(
        serde_json::to_string(&json!(body)).unwrap(),
        r#"{"cwd":"repo","deletions":0,"files":[],"insertions":0,"sessionId":"s-1"}"#
    );
}

#[test]
fn changes_with_every_part_keep_their_wire_text() {
    let body = ChangesResponse {
        base_sha_missing: true,
        branch: Some("main".to_string()),
        cwd: "repo".to_string(),
        deletions: 1,
        files: vec![ChangedFile {
            path: "a.rs".to_string(),
            status: " M".to_string(),
            orig_path: None,
            insertions: Some(2),
            deletions: Some(1),
        }],
        insertions: 2,
        pr: Some(json!({ "number": 4 })),
        session_id: "s-1",
        start_sha: Some("abc"),
    };
    assert_eq!(
        serde_json::to_string(&json!(body)).unwrap(),
        r#"{"baseShaMissing":true,"branch":"main","cwd":"repo","deletions":1,"files":[{"deletions":1,"insertions":2,"path":"a.rs","status":" M"}],"insertions":2,"pr":{"number":4},"sessionId":"s-1","startSha":"abc"}"#
    );
}
