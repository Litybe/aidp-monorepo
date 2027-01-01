//! `aidp gh pr-comment` posts a conversation comment through a scripted fake `gh`.

use crate::common;
use aidp_testkit::scripted_runner::ScriptedRunner;
use common::*;
use serde_json::Value;

const GH: &str = "gh";
const PR_COMMENT: &str = "pr-comment";
const BODY_FILE_FLAG: &str = "--body-file";
const STDIN_MARKER: &str = "-";
const REPO_SLUG: &str = "owner/name";
const PR_NUMBER: &str = "7";
const COMMENT_BODY: &str = "correction applied after the test pass";
const COMMENT_URL: &str = "https://github.com/owner/name/pull/7#issuecomment-99";
const REPLY_JSON: &str =
    r#"{"id":99,"html_url":"https://github.com/owner/name/pull/7#issuecomment-99"}"#;

/// The stdin body reaches the gh call and the reply is emitted as `{id, url}`.
#[test]
fn pr_comment_posts_the_stdin_body_and_emits_id_and_url() {
    let ws = workspace();
    let gh = ScriptedRunner::new().with_default_stdout(REPLY_JSON);
    let output = aidp(&ws)
        .runner(gh.runner())
        .args([
            GH,
            PR_COMMENT,
            REPO_SLUG,
            PR_NUMBER,
            BODY_FILE_FLAG,
            STDIN_MARKER,
        ])
        .write_stdin(COMMENT_BODY)
        .output()
        .expect("run aidp gh");

    assert_eq!(output.status.code(), Some(0));
    let reply: Value = serde_json::from_slice(&output.stdout).expect("stdout is JSON");
    assert_eq!(reply["id"], 99);
    assert_eq!(reply["url"], COMMENT_URL);
    let bodies = gh.inputs().join("\n");
    assert!(bodies.contains(COMMENT_BODY), "bodies: {bodies}");
}
