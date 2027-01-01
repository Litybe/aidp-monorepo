use super::*;
use serde_json::json;

const HUMAN_MERGE: &str = include_str!("../fixtures/step_control/human_merge.yaml");
const HUMAN_MERGE_LOOP: &str = include_str!("../fixtures/step_control/human_merge_loop.yaml");
const HUMAN_THEN_NOOP: &str = include_str!("../fixtures/step_control/human_then_noop.yaml");
const BUG_MERGE: &str = include_str!("../fixtures/step_control/bug_merge.yaml");
const MERGE_ONLY: &str = include_str!("../fixtures/step_control/merge_only.yaml");
const PIPELINE_THEN_NOOP: &str = include_str!("../fixtures/step_control/pipeline_then_noop.yaml");
const WAIT_ONLY: &str = include_str!("../fixtures/step_control/wait_only.yaml");
const LOOP_MAX: &str = include_str!("../fixtures/loop_max.yaml");
const AT: &str = "2026-10-02T08:00:00Z";
const KEY: &str = "LOC-1";
const STEP_APPROVAL: &str = "approval";
const STEP_HOLD: &str = "hold";
const STEP_FIX_LOOP: &str = "fix-loop";
const STEP_FIX: &str = "fix";
const STEP_CHECK: &str = "check";
const STEP_BUILD: &str = "build";
const STEP_AFTER: &str = "after";
const STEP_MERGE: &str = "merge";
const OUTPUT_MERGED_KEY: &str = "merged";
const OUTPUT_CONFLICT_KEY: &str = "conflict";
const DECISION_APPROVE: &str = "approve";
const DECISION_REJECT: &str = "reject";

type Stepped = (FlowState, Vec<Effect>);

fn def_of(text: &str) -> FlowDef {
    FlowDef::from_yaml(text).unwrap()
}

fn start(def: &FlowDef) -> Stepped {
    let event = Event::Start {
        ticket: json!({"source": "jira", "key": KEY}),
        at: AT.to_string(),
        entry: None,
    };
    advance(def, FlowState::new(KEY, def.clone()), event).unwrap()
}

fn send(def: &FlowDef, stepped: Stepped, event: Event) -> Stepped {
    advance(def, stepped.0, event).unwrap()
}

fn rejection(def: &FlowDef, state: FlowState, event: Event) -> RejectReason {
    advance(def, state, event)
        .unwrap_err()
        .reject_reason()
        .expect("a rejected event")
}

fn finish_with(step: &str, iteration: u32, outputs: &[(&str, Value)]) -> Event {
    let outputs: BTreeMap<String, Value> = outputs
        .iter()
        .map(|(key, value)| (key.to_string(), value.clone()))
        .collect();
    Event::ActionFinished {
        effect_id: effect_id(step, iteration, EffectName::RunAction.as_str()),
        outcome: ActionOutcome::Ok(outputs),
        at: AT.to_string(),
    }
}

fn finish(step: &str, iteration: u32) -> Event {
    finish_with(step, iteration, &[])
}

fn failed(step: &str, iteration: u32) -> Event {
    Event::ActionFinished {
        effect_id: effect_id(step, iteration, EffectName::RunAction.as_str()),
        outcome: ActionOutcome::TechnicalError("boom".to_string()),
        at: AT.to_string(),
    }
}

fn pipeline_done(step: &str, iteration: u32) -> Event {
    Event::PipelineFinished {
        effect_id: effect_id(step, iteration, EffectName::StartPipeline.as_str()),
        run_status: PipelineRunStatus::Done,
        outputs: BTreeMap::new(),
        at: AT.to_string(),
    }
}

fn decide(step: &str, decision: &str) -> Event {
    Event::HumanDecision {
        step: step.to_string(),
        decision: decision.to_string(),
        actor: "alexis".to_string(),
        at: AT.to_string(),
        report: None,
    }
}

fn retry_event(step: &str) -> Event {
    Event::Retry {
        step: step.to_string(),
        at: AT.to_string(),
    }
}

fn skip_event(step: &str) -> Event {
    Event::Skip {
        step: step.to_string(),
        at: AT.to_string(),
    }
}

fn effect_ids(stepped: &Stepped) -> Vec<String> {
    stepped.1.iter().map(|effect| effect.id.clone()).collect()
}

fn has_effect(stepped: &Stepped, id: &str) -> bool {
    effect_ids(stepped).iter().any(|candidate| candidate == id)
}

fn effect_position(stepped: &Stepped, id: &str) -> Option<usize> {
    effect_ids(stepped)
        .iter()
        .position(|candidate| candidate == id)
}

fn step_state<'a>(stepped: &'a Stepped, id: &str) -> &'a StepState {
    &stepped.0.steps[id]
}

fn emits_step_changed(stepped: &Stepped) -> bool {
    stepped.1.iter().any(|effect| {
        matches!(
            effect.kind,
            EffectKind::Emit {
                event: FlowEvent::StepChanged,
                ..
            }
        )
    })
}

#[test]
fn retry_of_a_running_pipeline_cancels_its_session_then_starts_it_again() {
    let def = def_of(PIPELINE_THEN_NOOP);
    let started = start(&def);
    let stale = pipeline_done(STEP_BUILD, 0);

    let stepped = send(&def, started, retry_event(STEP_BUILD));

    let cancel = effect_position(&stepped, "build:0:cancel_session").expect("a cancel");
    let launch = effect_position(&stepped, "build:1:start_pipeline").expect("a launch");
    assert!(cancel < launch);
    assert!(emits_step_changed(&stepped));
    assert_eq!(stepped.0.status, FlowStatus::Running);
    assert_eq!(rejection(&def, stepped.0, stale), RejectReason::StaleEffect);
}

#[test]
fn skip_of_a_running_pipeline_cancels_its_session_and_moves_on() {
    let def = def_of(PIPELINE_THEN_NOOP);
    let started = start(&def);
    let stale = pipeline_done(STEP_BUILD, 0);

    let stepped = send(&def, started, skip_event(STEP_BUILD));

    assert!(has_effect(&stepped, "build:0:cancel_session"));
    assert!(has_effect(&stepped, "after:0:run_action"));
    assert!(emits_step_changed(&stepped));
    assert_eq!(step_state(&stepped, STEP_BUILD).status, StepStatus::Skipped);
    assert_eq!(rejection(&def, stepped.0, stale), RejectReason::StaleEffect);
}

#[test]
fn retry_of_a_running_action_relaunches_it_and_drops_the_old_result() {
    let def = def_of(PIPELINE_THEN_NOOP);
    let started = send(&def, start(&def), pipeline_done(STEP_BUILD, 0));
    let stale = finish(STEP_AFTER, 0);

    let stepped = send(&def, started, retry_event(STEP_AFTER));

    assert!(has_effect(&stepped, "after:1:run_action"));
    assert!(emits_step_changed(&stepped));
    assert_eq!(rejection(&def, stepped.0, stale), RejectReason::StaleEffect);
}

#[test]
fn skip_of_a_running_action_moves_on() {
    let def = def_of(PIPELINE_THEN_NOOP);
    let started = send(&def, start(&def), pipeline_done(STEP_BUILD, 0));

    let stepped = send(&def, started, skip_event(STEP_AFTER));

    assert_eq!(step_state(&stepped, STEP_AFTER).status, StepStatus::Skipped);
    assert_eq!(stepped.0.status, FlowStatus::Done);
}

#[test]
fn retry_of_a_waiting_wait_step_starts_the_wait_again() {
    let def = def_of(WAIT_ONLY);
    let started = start(&def);
    assert_eq!(
        step_state(&started, STEP_HOLD).status,
        StepStatus::WaitingExternal
    );

    let stepped = send(&def, started, retry_event(STEP_HOLD));

    assert!(has_effect(&stepped, "hold:1:start_wait"));
    assert!(emits_step_changed(&stepped));
}

#[test]
fn skip_of_a_waiting_wait_step_moves_on() {
    let def = def_of(WAIT_ONLY);

    let stepped = send(&def, start(&def), skip_event(STEP_HOLD));

    assert_eq!(step_state(&stepped, STEP_HOLD).status, StepStatus::Skipped);
    assert_eq!(stepped.0.status, FlowStatus::Done);
}

#[test]
fn retry_of_a_waiting_human_step_resolves_its_inbox_entry_and_asks_again() {
    let def = def_of(HUMAN_THEN_NOOP);
    let started = start(&def);
    assert_eq!(
        step_state(&started, STEP_APPROVAL).status,
        StepStatus::WaitingHuman
    );

    let stepped = send(&def, started, retry_event(STEP_APPROVAL));

    let resolve = effect_position(&stepped, "approval:0:resolve_inbox").expect("a resolve");
    let create = effect_position(&stepped, "approval:1:create_inbox").expect("a new entry");
    assert!(resolve < create);
}

#[test]
fn skip_of_a_waiting_human_step_that_precedes_no_merge_is_allowed() {
    let def = def_of(HUMAN_THEN_NOOP);

    let stepped = send(&def, start(&def), skip_event(STEP_APPROVAL));

    assert!(has_effect(&stepped, "approval:0:resolve_inbox"));
    assert!(has_effect(&stepped, "after:0:run_action"));
    assert_eq!(
        step_state(&stepped, STEP_APPROVAL).status,
        StepStatus::Skipped
    );
}

#[test]
fn skip_of_a_human_step_before_a_merge_is_refused_with_its_own_reason() {
    for text in [HUMAN_MERGE, HUMAN_MERGE_LOOP] {
        let def = def_of(text);
        let stepped = start(&def);

        let reason = rejection(&def, stepped.0.clone(), skip_event(STEP_APPROVAL));

        assert_eq!(reason, RejectReason::HumanGate);
        assert_eq!(reason.code(), "human_gate_skip_refused");
        assert_eq!(
            step_state(&stepped, STEP_APPROVAL).status,
            StepStatus::WaitingHuman
        );
    }
}

#[test]
fn retry_of_a_human_step_before_a_merge_is_allowed() {
    let def = def_of(HUMAN_MERGE);

    let stepped = send(&def, start(&def), retry_event(STEP_APPROVAL));

    assert!(has_effect(&stepped, "approval:1:create_inbox"));
}

#[test]
fn retry_of_a_nested_step_targets_it_and_a_running_loop_targets_its_current_step() {
    let def = def_of(LOOP_MAX);
    let started = start(&def);
    let broken = send(
        &def,
        send(&def, started.clone(), finish(STEP_FIX, 0)),
        failed(STEP_CHECK, 0),
    );
    assert_eq!(broken.0.status, FlowStatus::Failed);

    let retried = send(&def, broken, retry_event(STEP_CHECK));

    assert!(has_effect(&retried, "check:1:run_action"));
    assert_eq!(retried.0.current.as_deref(), Some(STEP_CHECK));
    assert_eq!(retried.0.status, FlowStatus::Running);

    let through_loop = send(&def, started, retry_event(STEP_FIX_LOOP));
    assert!(has_effect(&through_loop, "fix:1:run_action"));
    assert_eq!(through_loop.0.current.as_deref(), Some(STEP_FIX));
}

#[test]
fn a_refused_retry_or_skip_carries_a_machine_code() {
    let def = def_of(PIPELINE_THEN_NOOP);
    let started = start(&def);

    let cases = [
        (
            retry_event(STEP_AFTER),
            RejectReason::NotActionable,
            "step_not_actionable",
        ),
        (
            skip_event("nowhere"),
            RejectReason::UnknownStep,
            "unknown_step",
        ),
    ];
    for (event, expected, code) in cases {
        let reason = rejection(&def, started.0.clone(), event);
        assert_eq!(reason, expected);
        assert_eq!(reason.code(), code);
    }

    let moved_on = send(&def, started, pipeline_done(STEP_BUILD, 0));
    let reason = rejection(&def, moved_on.0, skip_event(STEP_BUILD));
    assert_eq!(reason, RejectReason::NotCurrent);
    assert_eq!(reason.code(), "step_not_current");
}

#[test]
fn a_merge_that_reported_a_conflict_never_ends_the_run_done() {
    let def = def_of(MERGE_ONLY);
    let conflict = finish_with(
        STEP_MERGE,
        0,
        &[
            (OUTPUT_MERGED_KEY, json!(false)),
            (OUTPUT_CONFLICT_KEY, json!(true)),
        ],
    );

    let stepped = send(&def, start(&def), conflict);

    assert_eq!(stepped.0.status, FlowStatus::Escalated);
    assert_eq!(
        step_state(&stepped, STEP_MERGE)
            .reason
            .as_ref()
            .map(StepReason::as_str),
        Some(StepReason::MergeNotDone.as_str())
    );
}

#[test]
fn a_merge_that_merged_ends_the_run_done() {
    let def = def_of(MERGE_ONLY);
    let merged = finish_with(
        STEP_MERGE,
        0,
        &[
            (OUTPUT_MERGED_KEY, json!(true)),
            (OUTPUT_CONFLICT_KEY, json!(false)),
        ],
    );

    let stepped = send(&def, start(&def), merged);

    assert_eq!(stepped.0.status, FlowStatus::Done);
}

#[test]
fn only_an_approved_human_step_counts_as_the_approval_of_a_merge() {
    let def = def_of(HUMAN_MERGE);
    let started = start(&def);
    assert!(!crate::approval::holds_human_approval(&started.0));

    let approved = send(
        &def,
        started.clone(),
        decide(STEP_APPROVAL, DECISION_APPROVE),
    );
    assert!(crate::approval::holds_human_approval(&approved.0));

    let rejected = send(&def, started, decide(STEP_APPROVAL, DECISION_REJECT));
    assert!(!crate::approval::holds_human_approval(&rejected.0));

    let pending = start(&def);
    assert!(!crate::approval::holds_human_approval(&pending.0));
}

#[test]
fn a_skipped_human_step_is_never_an_approval() {
    let def = def_of(HUMAN_THEN_NOOP);

    let skipped = send(&def, start(&def), skip_event(STEP_APPROVAL));

    assert!(!crate::approval::holds_human_approval(&skipped.0));
}

const QUESTION: &str = "Which engine? [A / B]";

fn asked(def: &FlowDef) -> Stepped {
    let event = Event::AgentQuestion {
        step: STEP_BUILD.to_string(),
        detail: QUESTION.to_string(),
        at: AT.to_string(),
    };
    send(def, start(def), event)
}

#[test]
fn an_agent_question_keeps_the_step_running_and_marks_the_reason() {
    let def = def_of(PIPELINE_THEN_NOOP);

    let stepped = asked(&def);

    let row = step_state(&stepped, STEP_BUILD);
    assert_eq!(row.status, StepStatus::Running);
    assert_eq!(
        row.reason.as_ref().map(StepReason::as_str),
        Some("agent-question")
    );
    assert_eq!(row.detail.as_deref(), Some(QUESTION));
    assert_eq!(stepped.0.status, FlowStatus::Running);
}

#[test]
fn an_answer_clears_the_mark_and_resolves_the_inbox_entry() {
    let def = def_of(PIPELINE_THEN_NOOP);
    let event = Event::AgentAnswered {
        step: STEP_BUILD.to_string(),
        at: AT.to_string(),
    };

    let stepped = send(&def, asked(&def), event);

    let row = step_state(&stepped, STEP_BUILD);
    assert_eq!(row.status, StepStatus::Running);
    assert_eq!(row.reason, None);
    assert!(has_effect(&stepped, "build:0:resolve_inbox"));
}

#[test]
fn retry_skip_and_abort_of_a_waiting_agent_cancel_its_session_and_resolve_the_entry() {
    let def = def_of(PIPELINE_THEN_NOOP);
    for event in [
        retry_event(STEP_BUILD),
        skip_event(STEP_BUILD),
        Event::Abort { at: AT.to_string() },
    ] {
        let stepped = send(&def, asked(&def), event);

        assert!(has_effect(&stepped, "build:0:cancel_session"));
        assert!(has_effect(&stepped, "build:0:resolve_inbox"));
    }
}

#[test]
fn a_pipeline_ending_while_asked_clears_the_mark() {
    let def = def_of(PIPELINE_THEN_NOOP);

    let stepped = send(&def, asked(&def), pipeline_done(STEP_BUILD, 0));

    let row = step_state(&stepped, STEP_BUILD);
    assert_eq!(row.status, StepStatus::Done);
    assert_eq!(row.reason, None);
    assert!(has_effect(&stepped, "build:0:resolve_inbox"));
}

fn start_with_base(def: &FlowDef, base: Option<&str>) -> Stepped {
    let github = base.map_or(json!({}), |name| json!({"base_branch": name}));
    let event = Event::Start {
        ticket: json!({"source": "github", "key": KEY, "github": github}),
        at: AT.to_string(),
        entry: None,
    };
    advance(def, FlowState::new(KEY, def.clone()), event).unwrap()
}

#[test]
fn a_merge_into_a_parent_branch_needs_no_human_approval() {
    let def = def_of(BUG_MERGE);
    let started = start_with_base(&def, Some("feat/GH-5"));

    assert_eq!(
        step_state(&started, STEP_APPROVAL).status,
        StepStatus::Skipped
    );
    assert!(effect_ids(&started)
        .iter()
        .any(|id| id.starts_with(STEP_MERGE)));
    assert!(crate::approval::merge_is_authorized(&started.0));
    assert!(!crate::approval::holds_human_approval(&started.0));
}

#[test]
fn a_merge_into_the_default_branch_keeps_its_human_approval() {
    let def = def_of(BUG_MERGE);
    for base in [None, Some("main"), Some("master")] {
        let started = start_with_base(&def, base);

        assert_eq!(
            step_state(&started, STEP_APPROVAL).status,
            StepStatus::WaitingHuman
        );
        assert!(!crate::approval::merge_is_authorized(&started.0));

        let approved = send(&def, started, decide(STEP_APPROVAL, DECISION_APPROVE));
        assert!(crate::approval::merge_is_authorized(&approved.0));
    }
}

const POLICY_MERGE: &str = include_str!("../fixtures/step_control/policy_merge.yaml");
const STEP_POLICY: &str = "policy";
const OUTPUT_AUTO_MERGE: &str = "auto_merge";
const OUTPUT_HEAD_SHA: &str = "head_sha";
const POLICY_SHA: &str = "abc123";

fn policy_answer(auto_merge: bool, sha: &str) -> Event {
    finish_with(
        STEP_POLICY,
        0,
        &[
            (OUTPUT_AUTO_MERGE, json!(auto_merge)),
            (OUTPUT_HEAD_SHA, json!(sha)),
        ],
    )
}

#[test]
fn a_policy_that_allows_the_merge_authorizes_it_pinned_to_its_commit() {
    let def = def_of(POLICY_MERGE);
    let started = start_with_base(&def, None);
    assert!(!crate::approval::merge_is_authorized(&started.0));

    let allowed = send(&def, started, policy_answer(true, POLICY_SHA));

    assert_eq!(
        step_state(&allowed, STEP_APPROVAL).status,
        StepStatus::Skipped
    );
    assert!(effect_ids(&allowed)
        .iter()
        .any(|id| id.starts_with(STEP_MERGE)));
    assert!(crate::approval::merge_is_authorized(&allowed.0));
    assert!(!crate::approval::holds_human_approval(&allowed.0));
    assert_eq!(
        crate::approval::policy_merge_pin(&allowed.0).as_deref(),
        Some(POLICY_SHA)
    );
}

#[test]
fn a_policy_that_says_no_or_names_no_commit_leaves_the_merge_to_a_human() {
    let def = def_of(POLICY_MERGE);
    for answer in [policy_answer(false, POLICY_SHA), finish(STEP_POLICY, 0)] {
        let refused = send(&def, start_with_base(&def, None), answer);

        assert_eq!(
            step_state(&refused, STEP_APPROVAL).status,
            StepStatus::WaitingHuman
        );
        assert!(!crate::approval::merge_is_authorized(&refused.0));
        assert_eq!(crate::approval::policy_merge_pin(&refused.0), None);

        let approved = send(&def, refused, decide(STEP_APPROVAL, DECISION_APPROVE));
        assert!(crate::approval::merge_is_authorized(&approved.0));
        assert_eq!(crate::approval::policy_merge_pin(&approved.0), None);
    }
}

#[test]
fn a_skipped_policy_step_never_authorizes_a_merge() {
    let def = def_of(POLICY_MERGE);
    let skipped = send(&def, start_with_base(&def, None), skip_event(STEP_POLICY));

    assert_eq!(
        step_state(&skipped, STEP_POLICY).status,
        StepStatus::Skipped
    );
    assert_eq!(crate::approval::policy_approved_sha(&skipped.0), None);
    assert!(!crate::approval::merge_is_authorized(&skipped.0));
}

#[test]
fn policy_answers_on_two_commits_authorize_nothing() {
    let def = def_of(POLICY_MERGE);
    let mut allowed = send(
        &def,
        start_with_base(&def, None),
        policy_answer(true, POLICY_SHA),
    );
    let mut other = step_state(&allowed, STEP_POLICY).clone();
    other
        .outputs
        .insert(OUTPUT_HEAD_SHA.to_string(), json!("def456"));
    allowed.0.steps.insert(format!("loop/{STEP_POLICY}"), other);

    assert_eq!(crate::approval::policy_approved_sha(&allowed.0), None);
    assert!(!crate::approval::merge_is_authorized(&allowed.0));
}

#[test]
fn a_policy_answer_without_a_commit_authorizes_nothing_even_when_the_flow_skips_the_human() {
    let def = def_of(POLICY_MERGE);
    let unpinned = send(&def, start_with_base(&def, None), policy_answer(true, ""));

    assert_eq!(
        step_state(&unpinned, STEP_APPROVAL).status,
        StepStatus::Skipped
    );
    assert!(!crate::approval::merge_is_authorized(&unpinned.0));
}
