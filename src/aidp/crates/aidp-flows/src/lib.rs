//! Pure ticket workflow engine: flow model, validation, condition
//! evaluator and the `advance` state machine. No I/O of any kind.

#![cfg_attr(not(test), warn(clippy::disallowed_methods))]

pub mod approval;
pub mod error;
pub mod expr;
pub mod machine;
pub mod model;
pub mod models;
pub mod policy;
pub mod template;
pub mod validate;

pub use error::{FlowError, RejectReason};
pub use expr::{parse, Context, Expr};
pub use machine::{
    advance, effect_id, step_at_cursor, ActionOutcome, Effect, EffectKind, EffectName, Event,
    FlowEvent, FlowMachine, HumanDecision, ManualRequest, PipelineRunStatus, StepReason,
    FLOW_LABEL, MANUAL_PREFIX, OUTPUT_REPORT,
};
pub use model::{
    FlowDef, FlowState, FlowStatus, Frame, FrameKind, OnError, Step, StepKind, StepState,
    StepStatus,
};
pub use models::constants::failure::FAILURE_REASON_OUTPUT;
pub use validate::{validate, Catalog, Issue, IssueCode, Report};

#[cfg(test)]
#[path = "../tests/unit/enum_labels_tests.rs"]
mod enum_labels_tests;
