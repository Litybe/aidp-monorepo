//! The closed sets of the native run layer, one enum per file.

pub use aidp_gateway_sessions::models::enums::*;

pub mod agent_job_effect;
pub mod agent_job_event;
pub mod agent_job_phase;
pub mod agent_job_reject;
pub mod agent_job_state;
pub mod agent_outcome;
pub mod agent_verdict;
pub mod apply_verdict;
pub mod native_reason;
pub mod native_reply_error;
pub mod run_machine_effect;
pub mod run_machine_event;
pub mod run_machine_reject;
pub mod scope_consequence;
pub mod session_outcome;
pub mod stage_machine_effect;
pub mod stage_machine_event;
pub mod stage_machine_reject;

pub use agent_job_effect::AgentJobEffect;
pub use agent_job_event::AgentJobEvent;
pub use agent_job_phase::AgentJobPhase;
pub use agent_job_reject::AgentJobReject;
pub use agent_job_state::AgentJobState;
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
