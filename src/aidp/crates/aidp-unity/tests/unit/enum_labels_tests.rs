use crate::{
    models::enums::{
        CowHydrateAction, CowInterlockStatus, HeartbeatState, NunitResult, ReadyBlock,
        RefreshStatus,
    },
    TestPlatform,
};
use serde_json::json;

#[test]
fn cow_report_spellings_are_frozen() {
    assert_eq!(CowHydrateAction::LABELS, ["hydrated", "kept"]);
    assert_eq!(
        CowInterlockStatus::LABELS,
        ["closed", "busy", "unavailable"]
    );
}

#[test]
fn report_enums_keep_their_spellings() {
    let blocks = [
        ReadyBlock::CompileFailed,
        ReadyBlock::EditorClosed,
        ReadyBlock::EditorTimeout,
        ReadyBlock::EditorOpenFailed,
        ReadyBlock::GitFailed,
    ];
    assert_eq!(
        json!(blocks),
        json!([
            "compile-failed",
            "editor-closed",
            "editor-timeout",
            "editor-open-failed",
            "git-failed"
        ])
    );
    let statuses = [
        RefreshStatus::Skipped,
        RefreshStatus::Ok,
        RefreshStatus::CompileErrors,
        RefreshStatus::Timeout,
        RefreshStatus::EditorClosed,
    ];
    assert_eq!(
        json!(statuses),
        json!([
            "skipped",
            "ok",
            "compile_errors",
            "timeout",
            "editor_closed"
        ])
    );
}

#[test]
fn unknown_heartbeat_states_and_test_results_keep_their_text() {
    let states = json!(["idle", "quitting", "reloading", ""]);
    let parsed: Vec<HeartbeatState> = serde_json::from_value(states.clone()).unwrap();
    assert_eq!(parsed[0], HeartbeatState::Idle);
    assert_eq!(parsed[2], HeartbeatState::Other("reloading".to_string()));
    assert_eq!(json!(parsed), states);
    let results = ["Passed", "Failed", "Skipped", "Inconclusive", "Warning"];
    assert_eq!(json!(results.map(NunitResult::from)), json!(results));
}

#[test]
fn a_test_platform_is_serialised_as_it_is_spelled() {
    for platform in [
        TestPlatform::EditMode,
        TestPlatform::PlayMode,
        TestPlatform::All,
    ] {
        assert_eq!(json!(platform), json!(platform.as_str()));
    }
}
