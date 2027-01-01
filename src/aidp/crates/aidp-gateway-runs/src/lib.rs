//! The native run layer of the gateway daemon: pipeline runs driven stage by stage, their agent
//! jobs, launches and the model service.

#![cfg_attr(not(test), warn(clippy::disallowed_methods))]

use aidp_gateway_base::{
    bus, path_segments, purge_paths, retention, store, swr_cache, threads, time,
};
use aidp_gateway_sessions::{
    general_settings, pixellab_usage, projects, rag_mcp, runs, sessions, worktrees,
};

pub mod models;

pub mod agent_job_machine;
pub mod launcher;
pub mod model_service;
pub mod native_run_machine;
pub mod native_runs;
pub mod native_stage_machine;
pub mod pr_workspace_holder;
