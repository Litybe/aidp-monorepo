//! Definitions shared across the core.

pub mod agents_settings;
pub mod assumption;
pub(crate) mod build_ctx;
pub(crate) mod build_out;
pub mod cache_settings;
#[cfg(test)]
pub(crate) mod case_task;
pub mod constants;
pub mod doctor_tuning;
pub mod enums;
pub mod escalation;
pub mod exec_plan;
pub mod expr;
pub mod finding_location;
pub mod gate_spec;
pub mod gateway_config;
pub mod git;
pub mod knowledge_settings;
pub(crate) mod loop_request;
pub(crate) mod loop_signal;
pub mod memory_settings;
pub mod network_settings;
pub mod no_usage;
pub mod pipeline;
pub(crate) mod plan_request;
pub mod port;
pub mod process;
pub mod programs_settings;
pub mod prompt_form;
pub mod rule_violation;
pub mod run_import_progress;
pub mod run_import_report;
pub mod run_record;
pub mod run_state;
pub mod scope;
pub mod skill_frontmatter;
pub mod source_weights;
pub mod stack_inputs;
pub mod stage_context_request;
pub mod stage_spec;
pub mod system_settings;
pub mod typed_exit;
pub mod vault;
pub mod workflow_emit;

pub use typed_exit::TypedExit;
