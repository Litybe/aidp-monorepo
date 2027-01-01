//! The session layer of the gateway daemon: headless agent sessions, their queue and database,
//! projects, git worktrees, run states and costs.

#![cfg_attr(not(test), warn(clippy::disallowed_methods))]

use aidp_gateway_base::{
    bus, hermes_home, ids, json_store, observability, paths, purge_paths, retention, shutdown,
    store, threads, time,
};

pub mod models;

pub mod aidp_bin;
pub mod attachments;
mod bounded_base64;
pub mod builtin_providers;
#[cfg(test)]
#[path = "../../aidp-core/tests/unit/support/captured_logs.rs"]
pub(crate) mod captured_logs;
pub mod changes;
pub mod cost_routes;
pub mod diff_parser;
pub mod general_settings;
pub mod issue_cost;
pub mod mcp_configurations;
pub mod mcp_hub_launch;
pub mod mcp_hub_store;
pub mod mcp_workflow;
pub mod multi_budget;
pub mod pixellab_usage;
pub mod projects;
pub mod provider_config_file;
pub mod provider_quota_eval;
pub mod queue;
pub mod rag_mcp;
pub mod routing;
pub mod run_costs;
pub mod runs;
pub mod session_activity;
pub mod session_checkpoints;
pub mod session_context;
pub mod session_db;
pub mod session_images;
pub mod session_machine;
pub mod session_recost;
pub mod session_resume;
pub mod sessions;
pub mod ticket_ceiling;
pub mod ticket_cost;
mod ticket_route;
pub mod usage;
mod vault_database;
pub mod workflow_progress;
pub mod workspace_resolver;
pub mod worktrees;
