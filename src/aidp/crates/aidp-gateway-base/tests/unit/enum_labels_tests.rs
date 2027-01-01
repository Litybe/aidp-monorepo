use crate::models::enums::native_stage_status::NativeStageStatus;
use crate::models::enums::{
    flow_ticket_reason::FlowTicketReason, flow_verb::FlowVerb, image_media_type::ImageMediaType,
    inbox_action::InboxAction, inbox_kind::InboxKind, origin_kind::OriginKind,
    session_status::SessionStatus, workspace_kind::WorkspaceKind,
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
    assert_eq!(InboxAction::LABELS, ["decide", "open", "reply", "dismiss"]);
    assert_eq!(
        InboxKind::LABELS,
        [
            "flow.human",
            "pr.attention",
            "gate",
            "modelUpdate",
            "failure",
            "skippedAutomation",
            "runningSession"
        ]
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
        [
            "api",
            "ui",
            "ci",
            "flow",
            "review",
            "run",
            "pr-fix",
            "dispatcher",
            "preset",
            "studio-chat"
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

#[test]
fn the_routing_track_message_lists_every_track() {
    assert_eq!(
        crate::models::constants::settings::TRACK_NAMES,
        aidp_tickets::models::track::Track::LABELS.join(", ")
    );
}
