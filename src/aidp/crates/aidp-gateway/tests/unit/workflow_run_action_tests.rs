use super::*;
use serde_json::json;

const KEY: &str = "GH-7";

fn with(pairs: &[(&str, Value)]) -> BTreeMap<String, Value> {
    pairs
        .iter()
        .map(|(key, value)| (key.to_string(), value.clone()))
        .collect()
}

fn argv(with_values: &BTreeMap<String, Value>) -> Result<Vec<String>, String> {
    let (command, filled) = WorkflowRunAction::command(with_values);
    command.resolve_args(KEY, &filled)
}

#[test]
fn the_workflow_is_the_only_required_value() {
    let args = argv(&with(&[("workflow", json!("unity-tests.yml"))])).unwrap();
    assert_eq!(
        args,
        [
            "gh",
            "workflow-run",
            "--workflow",
            "unity-tests.yml",
            "--timeout-minutes",
            "90"
        ]
    );
    assert!(argv(&BTreeMap::new()).is_err());
}

#[test]
fn an_explicit_ref_wins_over_the_ticket_branch() {
    let args = argv(&with(&[
        ("workflow", json!("w.yml")),
        ("ref", json!("release/1")),
        ("branch", json!("feat/GH-7")),
    ]))
    .unwrap()
    .join(" ");
    assert!(args.contains("--ref release/1"));
    assert!(!args.contains("feat/GH-7"));
}

#[test]
fn the_ticket_branch_is_the_default_ref() {
    let args = argv(&with(&[
        ("workflow", json!("w.yml")),
        ("branch", json!("feat/GH-7")),
    ]))
    .unwrap()
    .join(" ");
    assert!(args.contains("--ref feat/GH-7"));
}

#[test]
fn inputs_artifact_and_run_dir_become_flags() {
    let args = argv(&with(&[
        ("workflow", json!("w.yml")),
        (
            "inputs",
            json!({"suite": "smoke", "retries": 2, "tpl": "{x}"}),
        ),
        ("artifact", json!("report")),
        ("run_dir", json!("C:/runs/1")),
        ("repo", json!("o/r")),
        ("timeout_minutes", json!("15")),
    ]))
    .unwrap();
    let line = args.join(" ");
    for expected in [
        "--input retries=2",
        "--input suite=smoke",
        "--input tpl={x}",
        "--artifact report",
        "--run-dir C:/runs/1",
        "--repo o/r",
        "--timeout-minutes 15",
    ] {
        assert!(line.contains(expected), "{expected} in {line}");
    }
}

#[test]
fn the_wait_is_read_from_a_number_a_text_or_defaults() {
    assert_eq!(
        timeout_minutes(&with(&[("timeout_minutes", json!(10))])),
        10
    );
    assert_eq!(
        timeout_minutes(&BTreeMap::new()),
        WORKFLOW_RUN_DEFAULT_MINUTES
    );
    assert_eq!(
        timeout_minutes(&with(&[("timeout_minutes", json!("x"))])),
        WORKFLOW_RUN_DEFAULT_MINUTES
    );
}

#[test]
fn facts_are_asked_for_by_name() {
    assert_eq!(
        WorkflowRunAction.placeholders(),
        ["workflow", "repo", "branch"]
    );
}
