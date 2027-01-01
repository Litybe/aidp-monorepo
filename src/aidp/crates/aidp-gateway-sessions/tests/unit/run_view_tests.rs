use super::*;
use serde_json::json;

#[test]
fn an_empty_run_view_keeps_its_wire_text() {
    let view = RunView {
        current_gate: None,
        done_count: 0,
        feature: None,
        pipeline_id: "dev".to_string(),
        repo: None,
        run_dir: "runs/run-1".to_string(),
        run_id: "run-1".to_string(),
        stage_count: 0,
        stages: Vec::new(),
        started_at: "2026-11-06T10:00:00Z".to_string(),
        status: "running",
        workflow_run_id: None,
        workspace_root: "repo".to_string(),
    };
    assert_eq!(
        serde_json::to_string(&json!(view)).unwrap(),
        r#"{"currentGate":null,"doneCount":0,"feature":null,"pipelineId":"dev","repo":null,"runDir":"runs/run-1","runId":"run-1","stageCount":0,"stages":[],"startedAt":"2026-11-06T10:00:00Z","status":"running","workflowRunId":null,"workspaceRoot":"repo"}"#
    );
}

#[test]
fn a_paused_run_view_keeps_its_wire_text() {
    let view = RunView {
        current_gate: Some(CurrentGate::persisted("plan")),
        done_count: 1,
        feature: Some("GH-1".to_string()),
        pipeline_id: "dev".to_string(),
        repo: Some("game".to_string()),
        run_dir: "runs/run-1".to_string(),
        run_id: "run-1".to_string(),
        stage_count: 2,
        stages: vec![
            RunStageView {
                duration_ms: Some(5),
                ended_at: Some("2026-11-06T10:01:00Z".to_string()),
                name: "scan".to_string(),
                stage_dir: "runs/run-1/scan".to_string(),
                started_at: Some("2026-11-06T10:00:00Z".to_string()),
                status: "done",
                tokens_used: Some(7),
            },
            RunStageView {
                duration_ms: None,
                ended_at: None,
                name: "plan".to_string(),
                stage_dir: "runs/run-1/plan".to_string(),
                started_at: None,
                status: "pending",
                tokens_used: None,
            },
        ],
        started_at: "2026-11-06T10:00:00Z".to_string(),
        status: "paused",
        workflow_run_id: Some("wf-1".to_string()),
        workspace_root: "repo".to_string(),
    };
    assert_eq!(
        serde_json::to_string(&json!(view)).unwrap(),
        r#"{"currentGate":{"anchorPersisted":true,"stage":"plan"},"doneCount":1,"feature":"GH-1","pipelineId":"dev","repo":"game","runDir":"runs/run-1","runId":"run-1","stageCount":2,"stages":[{"durationMs":5,"endedAt":"2026-11-06T10:01:00Z","name":"scan","stageDir":"runs/run-1/scan","startedAt":"2026-11-06T10:00:00Z","status":"done","tokensUsed":7},{"durationMs":null,"endedAt":null,"name":"plan","stageDir":"runs/run-1/plan","startedAt":null,"status":"pending","tokensUsed":null}],"startedAt":"2026-11-06T10:00:00Z","status":"paused","workflowRunId":"wf-1","workspaceRoot":"repo"}"#
    );
}
