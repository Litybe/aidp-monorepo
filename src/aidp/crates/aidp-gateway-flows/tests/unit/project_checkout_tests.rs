use super::*;
use aidp_flows::models::enums::WorkspaceMode;
use aidp_flows::{FlowDef, StepState};
use serde_json::json;

const KEY: &str = "unity-editor:p1";
const STEP: &str = "test";
const WAIT_REASON: &str = "resource:unity-editor";
const STARTED: &str = "2026-11-13T10:00:00.000Z";
const BLOCKED_MESSAGE: &str = "dirty files: a.cs";

fn project_state(status: FlowStatus, step: StepStatus) -> FlowState {
    let def = FlowDef {
        workspace: Some(WorkspaceMode::Project),
        ..FlowDef::default()
    };
    let mut state = FlowState::new("LOC-1", def);
    state.started_at = Some(STARTED.to_string());
    state.status = status;
    state.current = Some(STEP.to_string());
    state.steps.insert(
        STEP.to_string(),
        StepState {
            status: step,
            ..StepState::default()
        },
    );
    state
}

fn parked(mut state: FlowState, on_reason: bool) -> FlowState {
    let step = state.steps.get_mut(STEP).unwrap();
    step.status = StepStatus::WaitingExternal;
    if on_reason {
        step.reason = Some(aidp_flows::models::enums::StepReason::from(
            WAIT_REASON.to_string(),
        ));
    } else {
        step.detail = Some(WAIT_REASON.to_string());
    }
    state
}

fn released(mut state: FlowState) -> FlowState {
    state.effects_applied.insert(RELEASED_MARKER.to_string());
    state
}

#[test]
fn a_running_run_holds_the_resource() {
    let state = project_state(FlowStatus::Running, StepStatus::Running);

    assert_eq!(role_of(&state, KEY), (Some(KEY.to_string()), None));
}

#[test]
fn a_released_or_fresh_run_neither_holds_nor_waits() {
    let state = released(project_state(FlowStatus::Running, StepStatus::Running));
    let mut fresh = FlowState::new("LOC-2", FlowDef::default());
    fresh.status = FlowStatus::Running;

    assert_eq!(role_of(&state, KEY), (None, None));
    assert_eq!(role_of(&fresh, KEY), (None, None));
}

#[test]
fn a_parked_run_waits_whether_the_reason_sits_in_reason_or_detail() {
    for on_reason in [true, false] {
        let state = parked(
            project_state(FlowStatus::WaitingExternal, StepStatus::Running),
            on_reason,
        );

        assert_eq!(role_of(&state, KEY), (None, Some(KEY.to_string())));
    }
}

#[test]
fn a_paused_or_ended_waiter_leaves_the_queue() {
    for status in [
        FlowStatus::Paused,
        FlowStatus::Pausing,
        FlowStatus::Failed,
        FlowStatus::Escalated,
        FlowStatus::Aborted,
    ] {
        let state = parked(project_state(status, StepStatus::Running), true);

        assert_eq!(role_of(&state, KEY), (None, None), "{status:?}");
    }
}

#[test]
fn the_daemon_restores_a_run_that_is_not_actively_executing() {
    for status in [
        FlowStatus::Paused,
        FlowStatus::WaitingHuman,
        FlowStatus::Failed,
        FlowStatus::Escalated,
        FlowStatus::Aborted,
        FlowStatus::Done,
    ] {
        let state = project_state(status, StepStatus::Running);

        assert!(must_restore(&state), "{status:?}");
    }
}

#[test]
fn the_daemon_keeps_the_checkout_of_a_run_waiting_externally() {
    let state = project_state(FlowStatus::WaitingExternal, StepStatus::Running);

    assert!(!must_restore(&state));
}

#[test]
fn the_daemon_leaves_an_executing_run_alone() {
    for status in [FlowStatus::Running, FlowStatus::Pausing] {
        let state = project_state(status, StepStatus::Running);

        assert!(!must_restore(&state), "{status:?}");
    }
}

#[test]
fn the_daemon_never_restores_for_a_waiter_a_released_run_or_a_worktree_flow() {
    let waiter = parked(
        project_state(FlowStatus::Aborted, StepStatus::Running),
        true,
    );
    let done = released(project_state(FlowStatus::Paused, StepStatus::Running));
    let mut worktree = project_state(FlowStatus::Paused, StepStatus::Running);
    worktree.def.workspace = None;

    assert!(!must_restore(&waiter));
    assert!(!must_restore(&done));
    assert!(!must_restore(&worktree));
}

#[test]
fn the_merge_conflict_pipeline_never_needs_the_main_checkout() {
    assert!(!needs_main_checkout("merge-conflict"));
    assert!(needs_main_checkout("unity-test"));
}

#[test]
fn a_blocked_checkout_is_a_failure_with_its_message() {
    let blocked = ActionOutcome::Ok(BTreeMap::from([
        (OUTPUT_BLOCKED.to_string(), json!(true)),
        (OUTPUT_MESSAGE.to_string(), json!(BLOCKED_MESSAGE)),
    ]));

    assert_eq!(
        checkout_failure(&blocked),
        Some(format!("{CHECKOUT_BLOCKED_PREFIX}{BLOCKED_MESSAGE}"))
    );
}

#[test]
fn a_blocked_checkout_without_message_still_fails() {
    let blocked = ActionOutcome::Ok(BTreeMap::from([(OUTPUT_BLOCKED.to_string(), json!(true))]));

    assert_eq!(
        checkout_failure(&blocked),
        Some(format!(
            "{CHECKOUT_BLOCKED_PREFIX}{CHECKOUT_BLOCKED_DEFAULT}"
        ))
    );
}

#[test]
fn a_clean_checkout_is_not_a_failure() {
    let switched = ActionOutcome::Ok(BTreeMap::from([(OUTPUT_BLOCKED.to_string(), json!(false))]));

    assert_eq!(checkout_failure(&switched), None);
    assert_eq!(checkout_failure(&ActionOutcome::Ok(BTreeMap::new())), None);
}

#[test]
fn an_errored_or_parked_checkout_is_a_failure() {
    let technical = ActionOutcome::TechnicalError("git failed".to_string());
    let parked = ActionOutcome::WaitingExternal {
        reason: WAIT_REASON.to_string(),
        outputs: BTreeMap::new(),
    };

    assert_eq!(checkout_failure(&technical), Some("git failed".to_string()));
    assert_eq!(
        checkout_failure(&parked),
        Some(CHECKOUT_UNEXPECTED.to_string())
    );
}

#[test]
fn an_agent_question_wait_keeps_the_main_checkout() {
    let mut state = project_state(FlowStatus::Running, StepStatus::Running);
    let step = state.steps.get_mut(STEP).unwrap();
    step.reason = Some(aidp_flows::models::enums::StepReason::AgentQuestion);

    assert!(!must_restore(&state));
    assert_eq!(role_of(&state, KEY), (Some(KEY.to_string()), None));
}

#[test]
fn unity_sync_takes_the_checkout_like_git_checkout() {
    assert!(needs_checkout(ACTION_UNITY_SYNC));
    assert!(needs_checkout(ACTION_GIT_CHECKOUT));
    assert!(is_checkout_action(ACTION_UNITY_SYNC));
    assert!(!needs_checkout(ACTION_UNITY_RESTORE));
}

#[test]
fn unity_restore_gives_the_checkout_back_like_git_restore() {
    assert!(is_restore_action(ACTION_UNITY_RESTORE));
    assert!(is_restore_action(ACTION_GIT_RESTORE));
    assert!(!is_restore_action(ACTION_UNITY_SYNC));
}
