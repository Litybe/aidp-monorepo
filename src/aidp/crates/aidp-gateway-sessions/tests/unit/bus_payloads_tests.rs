use super::*;
use crate::models::rate_limit_event::RateLimitEvent;
use crate::models::session_summary::SessionSummary;
use crate::models::worktree_remove_failed::WorktreeRemoveFailed;
use aidp_gateway_base::models::enums::session_status::SessionStatus;
use aidp_gateway_base::models::origin::Origin;
use std::path::Path;

#[test]
fn a_dequeued_session_omits_what_its_reason_does_not_carry() {
    let cancelled = SessionDequeued::new("q1", "p1", DequeueReason::Cancelled);
    assert_eq!(
        serde_json::to_string(&cancelled).unwrap(),
        r#"{"projectId":"p1","queueId":"q1","reason":"cancelled"}"#
    );
    let failed = SessionDequeued {
        error: Some("no slot"),
        session_id: Some("s1"),
        ..SessionDequeued::new("q1", "p1", DequeueReason::Failed)
    };
    assert_eq!(
        serde_json::to_string(&failed).unwrap(),
        r#"{"error":"no slot","projectId":"p1","queueId":"q1","reason":"failed","sessionId":"s1"}"#
    );
}

#[test]
fn an_unknown_rate_window_and_a_failed_removal_keep_their_keys() {
    let rate = RateLimitEvent {
        five_hour: Some(0.5),
        is_using_overage: false,
        seven_day: None,
        status: "allowed",
    };
    assert_eq!(
        serde_json::to_string(&rate).unwrap(),
        r#"{"fiveHour":0.5,"isUsingOverage":false,"sevenDay":null,"status":"allowed"}"#
    );
    let removal = WorktreeRemoveFailed {
        attempts: 1,
        error: "locked",
        key: "s1",
        path: Path::new("wt"),
    };
    assert_eq!(
        serde_json::to_string(&removal).unwrap(),
        r#"{"attempts":1,"error":"locked","key":"s1","path":"wt"}"#
    );
}

#[test]
fn a_session_summary_writes_absent_values_as_null_and_skips_resumed() {
    let origin = Origin::new("ui");
    let summary = SessionSummary {
        archived: false,
        automation_id: None,
        automation_run_id: None,
        context: None,
        engine: "prompt",
        kind: None,
        origin: &origin,
        pinned: false,
        project_id: "p1",
        project_name: "P",
        resumed: false,
        session_id: "s1",
        status: SessionStatus::Queued,
        target: None,
        tasks: &[],
        template_id: None,
        title: None,
        unread: false,
    };
    assert_eq!(
        serde_json::to_string(&summary).unwrap(),
        r#"{"archived":false,"automationId":null,"automationRunId":null,"context":null,"engine":"prompt","kind":null,"origin":{"kind":"ui"},"pinned":false,"projectId":"p1","projectName":"P","sessionId":"s1","status":"queued","target":null,"tasks":[],"templateId":null,"title":null,"unread":false}"#
    );
}
