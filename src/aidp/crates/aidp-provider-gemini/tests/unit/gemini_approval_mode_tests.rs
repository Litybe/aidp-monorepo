use aidp_agents::PermissionMode;

use super::GeminiApprovalMode;

/// Straight port of THEIRS `every_permission_mode_maps_to_an_approval_mode`, on the neutral modes.
#[test]
fn every_permission_mode_maps_to_an_approval_mode() {
    let expected = [
        (PermissionMode::Default, "default"),
        (PermissionMode::DontAsk, "default"),
        (PermissionMode::AcceptEdits, "auto_edit"),
        (PermissionMode::Bypass, "yolo"),
        (PermissionMode::Auto, "yolo"),
        (PermissionMode::Plan, "plan"),
    ];
    for (mode, approval) in expected {
        assert_eq!(
            GeminiApprovalMode::for_permission_mode(mode).as_str(),
            approval,
            "{mode:?}"
        );
    }
}

/// New: the table covers every mode, so a new mode cannot be left unmapped by the test.
#[test]
fn the_mapping_covers_every_permission_mode() {
    for mode in PermissionMode::ALL {
        let _ = GeminiApprovalMode::for_permission_mode(mode).as_str();
    }
    assert_eq!(PermissionMode::ALL.len(), 6);
}
