//! Pure ticket workflow engine: flow model, validation, condition
//! evaluator and the `advance` state machine. No I/O of any kind.

#![cfg_attr(not(test), warn(clippy::disallowed_methods))]

pub mod approval;
pub mod expr;
pub mod machine;
pub mod model;
pub mod models;
pub mod policy;
pub mod template;
pub mod validate;

pub use crate::models::enums::{flow_error::FlowError, reject_reason::RejectReason};
pub use crate::models::{
    catalog::Catalog, enums::issue_code::IssueCode, issue::Issue, report::Report,
};
pub use crate::models::{context::Context, enums::expr::Expr};
pub use crate::models::{
    effect::Effect,
    enums::{
        action_outcome::ActionOutcome, effect_kind::EffectKind, effect_name::EffectName,
        event::Event, flow_event::FlowEvent, human_decision::HumanDecision,
        manual_request::ManualRequest, pipeline_run_status::PipelineRunStatus,
    },
};
pub use crate::models::{
    enums::{
        flow_status::FlowStatus, frame_kind::FrameKind, on_error::OnError, step_kind::StepKind,
        step_status::StepStatus,
    },
    flow_def::FlowDef,
    flow_state::FlowState,
    frame::Frame,
    step::Step,
    step_state::StepState,
};
pub use models::constants::failure::FAILURE_REASON_OUTPUT;

#[cfg(test)]
#[path = "../tests/unit/enum_labels_tests.rs"]
mod enum_labels_tests;
