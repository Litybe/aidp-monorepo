use super::GeminiApprovalMode;
use crate::models::constants::permission_mode;

const UNKNOWN_MODE: &str = "somethingElse";

/// Every aidp permission mode maps to one approval mode; the unattended ones never ask.
#[test]
fn every_permission_mode_maps_to_an_approval_mode() {
    let expected = [
        (permission_mode::DEFAULT, "default"),
        (permission_mode::DONT_ASK, "default"),
        (permission_mode::ACCEPT_EDITS, "auto_edit"),
        (permission_mode::BYPASS_PERMISSIONS, "yolo"),
        (permission_mode::AUTO, "yolo"),
        (permission_mode::PLAN, "plan"),
    ];
    for (mode, approval) in expected {
        assert_eq!(
            GeminiApprovalMode::for_permission_mode(mode).as_str(),
            approval,
            "{mode}"
        );
    }
}

/// A mode the mapping does not know stays on the strictest approval mode.
#[test]
fn unknown_permission_mode_stays_on_default() {
    assert_eq!(
        GeminiApprovalMode::for_permission_mode(UNKNOWN_MODE),
        GeminiApprovalMode::Default
    );
}
