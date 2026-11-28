use super::*;

const REAL_LAUNCH: &str = r#"Workflow launched in background. Task ID: wfd2utyf9
Summary: ai-dev-pipeline v7 - pr-comments (run 20260916-080908-cfd8)
Transcript dir: C:\Users\a.vuk-ext\.claude\projects\C--CODE--Net-cheat-aml-service\b9aa69bc-d05a-468e-87fc-893266eb2261\subagents\workflows\wf_6031c410-9e3
Script file: C:\CODE\AIDP\Pipelines\cheat-aml-service\488\20260916-080908-cfd8\workflow.js
(Edit this file with Write/Edit and re-invoke Workflow with {scriptPath: "..."} to iterate without resending the script.)
Run ID: wf_6031c410-9e3
To resume after ..."#;

#[test]
fn parses_real_workflow_launch() {
    let (run_id, transcript_dir) =
        parse_workflow_launch(REAL_LAUNCH).expect("should parse a real launch");
    assert_eq!(run_id, "wf_6031c410-9e3");
    assert!(transcript_dir
        .to_string_lossy()
        .ends_with("wf_6031c410-9e3"));
}

#[test]
fn rejects_plan_mode_refusal() {
    assert!(parse_workflow_launch("Review dynamic workflow before running").is_none());
}

#[test]
fn rejects_tool_use_error() {
    let content = "<tool_use_error>scriptPath must be a script path this tool returned, \
        not a hand-written path.</tool_use_error>";
    assert!(parse_workflow_launch(content).is_none());
}
