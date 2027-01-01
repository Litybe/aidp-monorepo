//! The native run layer of the gateway daemon: pipeline runs driven stage by stage, their agent
//! jobs, launches and the model service.

#![cfg_attr(not(test), warn(clippy::disallowed_methods))]

pub mod models;

pub mod agent_job_machine;
pub mod launcher;
pub mod model_service;
pub mod native_run_machine;
pub mod native_runs;
pub mod native_stage_machine;
pub mod pr_workspace_holder;
