use crate::models::enums::native_stage_status::NativeStageStatus;
use crate::models::enums::{
    FlowTicketReason, FlowVerb, ImageMediaType, InboxAction, InboxKind, OriginKind,
    SessionEventKind, SessionStatus, WorkspaceKind,
};

#[test]
fn wire_spellings_are_frozen() {
    assert_eq!(
        FlowTicketReason::LABELS,
        [
            "flow-started",
            "flow-progress",
            "flow escalated",
            "flow failed",
            "budget"
        ]
    );
    assert_eq!(
        FlowVerb::LABELS,
        ["pause", "resume", "abort", "retry", "skip", "approve", "reject", "click", "verdict"]
    );
    assert_eq!(
        ImageMediaType::LABELS,
        ["image/png", "image/jpeg", "image/gif", "image/webp"]
    );
    assert_eq!(InboxAction::LABELS, ["decide", "open", "reply"]);
    assert_eq!(
        InboxKind::LABELS,
        ["flow.human", "pr.attention", "gate", "modelUpdate"]
    );
    assert_eq!(
        NativeStageStatus::LABELS,
        [
            "pending",
            "running",
            "done",
            "failed",
            "skipped",
            "cancelled"
        ]
    );
    assert_eq!(
        OriginKind::LABELS,
        ["api", "ui", "ci", "flow", "review", "run", "pr-fix"]
    );
    assert_eq!(
        SessionEventKind::LABELS,
        [
            "workflow_progress",
            "system",
            "text",
            "thinking",
            "question",
            "tool_use",
            "tool_result",
            "turn_end",
            "raw",
            "log",
            "error",
            "user_reply",
            "user_message",
        ]
    );
    assert_eq!(
        SessionStatus::LABELS,
        [
            "queued",
            "starting",
            "running",
            "waiting_user",
            "cancelling",
            "done",
            "failed",
            "cancelled",
            "orphaned",
            "idle",
        ]
    );
    assert_eq!(
        WorkspaceKind::LABELS,
        ["project", "ticket", "scratch", "path", "prworktree"]
    );
}
