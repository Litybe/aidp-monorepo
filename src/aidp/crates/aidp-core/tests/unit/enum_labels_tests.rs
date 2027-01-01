use crate::findings::Severity;
use crate::guard::Sev;
use crate::kg::{KnowledgeGraphStatus, Refresh};
use crate::knowledge::Decision;
use crate::models::enums::agent_role::AgentRole;
use crate::models::enums::auto_answer_reason::AutoAnswerReason;
use crate::models::enums::effort_level::EffortLevel;
use crate::models::enums::envelope_status::EnvelopeStatus;
use crate::models::enums::knowledge_route::KnowledgeRoute;
use crate::models::enums::model_tier::ModelTier;
use crate::models::enums::review_axis::ReviewAxis;
use crate::models::enums::run_status::RunStatus;
use crate::models::enums::workflow_status::WorkflowStatus;
use crate::models::enums::{
    complexity_bucket::ComplexityBucket, gate_decision_kind::GateDecisionKind,
    usage_source::UsageSource,
};
use crate::models::run_state::StageStatus;
use crate::Format;

#[test]
fn run_and_stage_spellings_are_frozen() {
    assert_eq!(
        RunStatus::LABELS,
        [
            "pending",
            "running",
            "waiting_gate",
            "paused",
            "done",
            "failed",
            "cancelled"
        ]
    );
    assert_eq!(
        StageStatus::LABELS,
        ["pending", "in_progress", "success", "cancel", "skipped"]
    );
    assert_eq!(
        WorkflowStatus::LABELS,
        [
            "done",
            "paused",
            "awaiting_gate",
            "awaiting_plan",
            "awaiting_composite",
            "unknown"
        ]
    );
    assert_eq!(
        EnvelopeStatus::LABELS,
        ["completed", "needs_review", "blocked", "failed", "unknown"]
    );
    assert_eq!(
        GateDecisionKind::LABELS,
        ["approve", "revise", "abort", "pending"]
    );
    assert_eq!(UsageSource::LABELS, ["jsonl", "budget", "unavailable"]);
    assert_eq!(ComplexityBucket::LABELS, ["small", "medium", "large"]);
}

#[test]
fn pipeline_and_report_spellings_are_frozen() {
    assert_eq!(
        AgentRole::LABELS,
        ["analyzer", "planner", "executor", "reviewer", "custom"]
    );
    assert_eq!(AgentRole::parse("critic"), AgentRole::Custom);
    assert_eq!(
        AutoAnswerReason::LABELS,
        ["recommended", "first-option", "no-option"]
    );
    assert_eq!(
        EffortLevel::LABELS,
        ["low", "medium", "high", "xhigh", "max"]
    );
    assert_eq!(
        KnowledgeRoute::LABELS,
        ["code", "art", "map", "doc", "audio", "tooling"]
    );
    assert_eq!(ModelTier::LABELS, ["medium", "high", "low", "fabulous"]);
    assert_eq!(
        ReviewAxis::LABELS,
        [
            "correctness",
            "security",
            "performance",
            "maintainability",
            "synthesis"
        ]
    );
    assert_eq!(Severity::LABELS, ["info", "minor", "major", "blocking"]);
    assert_eq!(Sev::LABELS, ["low", "medium", "high", "critical"]);
    assert_eq!(Refresh::LABELS, ["lazy", "always", "never"]);
    assert_eq!(
        KnowledgeGraphStatus::LABELS,
        ["fresh", "reused", "skipped", "failed"]
    );
    assert_eq!(
        Decision::LABELS,
        ["update", "create", "ambiguous", "supersede"]
    );
    assert_eq!(
        Format::LABELS,
        ["json-compact", "json-pretty", "ndjson", "text"]
    );
}
