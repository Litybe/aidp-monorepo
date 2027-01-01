use crate::models::enums::route_kind::RouteKind;
use crate::models::enums::session_event_kind::SessionEventKind;
use crate::models::enums::unenforced_rules::UnenforcedRules;

#[test]
fn config_spellings_are_frozen() {
    assert_eq!(RouteKind::LABELS, ["stage", "session", "delegation"]);
    assert_eq!(UnenforcedRules::LABELS, ["refuse", "allow"]);
}

#[test]
fn session_event_kinds_are_frozen() {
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
            "model",
            "image",
        ]
    );
}
