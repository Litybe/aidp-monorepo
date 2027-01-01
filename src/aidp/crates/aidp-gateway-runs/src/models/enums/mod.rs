//! The closed sets of the native run layer, one enum per file.

pub(crate) mod agent_job_effect;
pub(crate) mod agent_job_event;
pub(crate) mod agent_job_phase;
pub(crate) mod agent_job_reject;
pub(crate) mod agent_outcome;
pub(crate) mod agent_verdict;
pub mod apply_verdict;
pub mod gate_state;
pub mod native_reason;
pub mod native_reply_error;
pub(crate) mod run_machine_effect;
pub(crate) mod run_machine_event;
pub(crate) mod run_machine_reject;
pub mod scope_consequence;
pub mod session_outcome;
pub(crate) mod stage_machine_effect;
pub(crate) mod stage_machine_event;
pub(crate) mod stage_machine_reject;
pub mod task_tree;

pub use agent_job_effect::AgentJobEffect;
pub use agent_job_event::AgentJobEvent;
pub use agent_job_phase::AgentJobPhase;
pub use agent_job_reject::AgentJobReject;
pub use agent_outcome::AgentOutcome;
pub use agent_verdict::AgentVerdict;
pub use run_machine_effect::RunMachineEffect;
pub use run_machine_event::RunMachineEvent;
pub use run_machine_reject::RunMachineReject;
pub use stage_machine_effect::StageMachineEffect;
pub use stage_machine_event::StageMachineEvent;
pub use stage_machine_reject::StageMachineReject;

#[cfg(test)]
#[path = "../../../tests/unit/enums_tests.rs"]
mod enums_tests;
