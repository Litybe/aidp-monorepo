//! The ticket flow layer of the gateway daemon: the flow executor, its store and recovery, and
//! the pull request status it reads.

#![cfg_attr(not(test), warn(clippy::disallowed_methods))]

#[cfg(test)]
use aidp_gateway_base::routes;
use aidp_gateway_base::{
    bus, path_segments, purge_paths, retention, shutdown, store, swr_cache, threads, time,
    unity_lock,
};
use aidp_gateway_runs::{launcher, native_runs, pr_workspace_holder};
#[cfg(test)]
use aidp_gateway_sessions::usage;
use aidp_gateway_sessions::{
    changes, mcp_workflow, projects, runs, sessions, ticket_ceiling, worktrees,
};

pub mod models;

pub mod flows;
pub mod prs;

#[cfg(test)]
#[path = "../tests/unit/pr_status_fixture.rs"]
mod pr_status_fixture;
