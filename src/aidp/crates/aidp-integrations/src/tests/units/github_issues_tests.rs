use super::*;
use aidp_core::models::enums::HasErrorKind;
use aidp_testkit::scripted_runner::ScriptedRunner;
use std::sync::Arc;

fn port(runner: &Arc<ScriptedRunner>) -> GhIssuePort {
    GhIssuePort::with_runner(runner.clone())
}

const LIST: &str = r#"[
  {"number":12,"title":"Dash","body":"Dépend de #3\n- CA-1 ok","state":"OPEN","url":"https://github.com/o/r/issues/12",
   "labels":[{"name":"dev"},{"name":"aidp:ready"}],
   "milestone":{"number":2,"title":"v0.2","dueOn":"2026-12-01T00:00:00Z"},
   "createdAt":"2026-11-01T10:00:00Z","updatedAt":"2026-11-02T10:00:00Z"},
  {"number":13,"title":"Sans milestone","body":"","state":"OPEN","url":"u","labels":[],"milestone":null}
]"#;

#[test]
fn the_default_port_uses_the_runner_of_the_caller() {
    let runner = Arc::new(ScriptedRunner::new().rule("issue list", 0, LIST));
    let port = crate::gh::with_runner(runner.clone(), GhIssuePort::new);
    assert_eq!(port.list_open("o/r", 50).unwrap().len(), 2);
    assert_eq!(runner.calls().len(), 1);
}

#[test]
fn list_open_reads_gh_json_and_asks_for_the_limit() {
    let runner = Arc::new(ScriptedRunner::new().rule("issue list", 0, LIST));
    let issues = port(&runner).list_open("o/r", 50).unwrap();
    assert_eq!(issues.len(), 2);
    assert_eq!(issues[0].number, 12);
    assert_eq!(issues[0].labels, vec!["dev", "aidp:ready"]);
    assert_eq!(issues[0].state, IssueState::Open);
    let milestone = issues[0].milestone.as_ref().unwrap();
    assert_eq!(milestone.title, "v0.2");
    assert!(milestone.due_on.is_some());
    assert!(issues[1].milestone.is_none());
    let call = &runner.calls()[0];
    assert!(call.contains("--repo o/r"), "{call}");
    assert!(call.contains("--limit 50"), "{call}");
    assert!(
        call.contains("--json number,title,body,labels,milestone,state"),
        "{call}"
    );
}

#[test]
fn view_reads_rest_json_and_maps_not_found_to_none() {
    let rest = r#"{"number":3,"title":"t","body":"b","state":"closed","html_url":"h",
        "labels":[{"name":"bug"}],"milestone":{"title":"m","due_on":null}}"#;
    let runner = Arc::new(
        ScriptedRunner::new()
            .rule("issues/3", 0, rest)
            .fail("issues/4", "gh: Not Found (HTTP 404)"),
    );
    let issue = port(&runner).view("o/r", 3).unwrap().unwrap();
    assert_eq!(issue.state, IssueState::Closed);
    assert_eq!(issue.url, "h");
    assert!(port(&runner).view("o/r", 4).unwrap().is_none());
}

#[test]
fn blocked_by_reads_native_dependencies_with_their_repository() {
    let deps = r#"[{"number":7,"state":"open","repository_url":"https://api.github.com/repos/o/other"},
                   {"number":8,"state":"closed"}]"#;
    let runner = Arc::new(ScriptedRunner::new().rule("dependencies/blocked_by", 0, deps));
    let found = port(&runner).blocked_by("o/r", 1).unwrap();
    assert_eq!(found.len(), 2);
    assert_eq!((found[0].repo.as_str(), found[0].number), ("o/other", 7));
    assert_eq!(found[0].state, IssueState::Open);
    assert_eq!(found[1].repo, "o/r");
    assert_eq!(found[1].state, IssueState::Closed);
}

#[test]
fn blocked_by_is_empty_when_the_route_does_not_exist() {
    let runner = Arc::new(ScriptedRunner::new().fail("blocked_by", "HTTP 404"));
    assert!(port(&runner).blocked_by("o/r", 1).unwrap().is_empty());
}

#[test]
fn edit_labels_posts_the_added_and_deletes_each_removed_label_encoded() {
    let runner = Arc::new(ScriptedRunner::new().fail("labels/aidp%3Aold", "Not Found (HTTP 404)"));
    port(&runner)
        .edit_labels(
            "o/r",
            9,
            &["aidp:review".to_string()],
            &["aidp:old".to_string(), "aidp:other".to_string()],
        )
        .unwrap();
    let calls = runner.calls();
    assert!(
        calls[0].starts_with("api -X POST repos/o/r/issues/9/labels --input"),
        "{calls:?}"
    );
    assert!(
        calls[1].contains("-X DELETE repos/o/r/issues/9/labels/aidp%3Aold"),
        "{calls:?}"
    );
    assert!(calls[2].contains("labels/aidp%3Aother"), "{calls:?}");
}

#[test]
fn edit_labels_surfaces_a_real_failure() {
    let runner = Arc::new(ScriptedRunner::new().fail("-X POST", "HTTP 403 forbidden"));
    let result = port(&runner).edit_labels("o/r", 9, &["x".to_string()], &[]);
    assert!(result.is_err());
}

#[test]
fn comment_posts_a_body_file_and_returns_the_url() {
    let runner = Arc::new(ScriptedRunner::new().rule(
        "issues/5/comments",
        0,
        r#"{"id":1,"html_url":"https://c/1"}"#,
    ));
    let url = port(&runner).comment("o/r", 5, "rapport").unwrap();
    assert_eq!(url.as_deref(), Some("https://c/1"));
    assert!(runner.calls()[0].contains("--input"));
}

#[test]
fn a_gh_not_found_is_typed_and_stays_an_upstream_failure() {
    let failed = |stderr: &str| {
        IntegrationError::from(aidp_core::tool_client::ToolError::Failed {
            command: "gh".to_string(),
            stderr: stderr.to_string(),
        })
    };
    let absent = failed("gh: Not Found (HTTP 404)");
    assert!(matches!(absent, IntegrationError::Absent(_)));
    assert_eq!(absent.kind(), aidp_core::models::enums::ErrorKind::Upstream);
    assert_eq!(absent.to_string(), "gh: Not Found (HTTP 404)");
    assert!(matches!(failed("HTTP 502"), IntegrationError::Domain(_)));
}
