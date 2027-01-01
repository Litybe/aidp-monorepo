//! aidp gateway — the resident control plane of the AI dev pipeline.
//!
//! Every business rule lives here (Rust), the viewer only renders:
//! - **sessions**: each pipeline run is a headless `claude -p` process (stream-json), persisted, resumable;
//! - **automations**: cron / interval / one-shot / inbound webhook / internal event hooks / CI heartbeat;
//! - **guards**: subscription rate-limit window, per-session budget, API-key stripping (Max subscription only);
//! - **bus**: every fact is an event, exposed over SSE for the UI and consumed by event-triggered automations.
//!
//! `aidp gateway serve` runs the daemon; [`cli_api`] holds the one-shot HTTP client verbs.

#![cfg_attr(not(test), warn(clippy::disallowed_methods))]

pub use aidp_gateway_base::{
    bus, hermes_home, ids, observability, path_segments, paths, purge_paths, retention, routes,
    shutdown, store, swr_cache, threads, time, unity_lock,
};
pub use aidp_gateway_flows::{flows, prs};
pub use aidp_gateway_runs::{
    agent_job_machine, launcher, model_service, native_run_machine, native_runs,
    native_stage_machine, pr_workspace_holder,
};
pub use aidp_gateway_sessions::{
    aidp_bin, attachments, builtin_providers, changes, cost_routes, diff_parser, general_settings,
    issue_cost, mcp_configurations, mcp_hub_store, mcp_workflow, multi_budget, pixellab_usage,
    projects, provider_config_file, provider_quota_eval, queue, routing, run_costs, runs,
    session_activity, session_checkpoints, session_context, session_db, session_images,
    session_machine, session_recost, session_resume, sessions, ticket_ceiling, ticket_cost, usage,
    workflow_progress, workspace_resolver, worktrees,
};

#[cfg(test)]
extern crate self as aidp_gateway;
#[cfg(test)]
#[path = "../tests/common/config.rs"]
mod test_config;

pub mod agent_tools;
pub mod app_state;
pub mod art_assets;
pub mod attention;
pub mod automation_command;
pub mod automations;
pub mod catalog;
pub mod ci_tests;
pub mod cli_api;
pub mod client;
pub mod cron;
pub mod crypto;
pub mod daemon_lock;
pub mod dictation;
pub mod dispatcher;
pub mod doctor;
pub mod github_rate_limit;
pub mod github_repos;
pub mod health;
pub mod hermes_cron;
pub mod http;
pub mod inbox;
pub mod json_store;
pub mod launch_defaults;
pub mod launch_gates;
pub mod legacy_archive;
mod lenient_body;
pub mod local_view;
pub mod manual_run;
mod mcp_entry;
pub mod mcp_hub;
pub mod mcp_hub_catalog;
pub mod mcp_hub_config;
pub mod mcp_hub_session;
pub mod mcp_servers;
pub mod mcp_upstream;
pub mod mcp_workflows;
pub mod memory_ingest;
pub mod memory_routes;
pub mod model_routes;
pub mod model_update;
pub mod models;
pub mod net;
pub mod owned_sessions;
pub mod pr_actions;
pub mod pr_adoption;
pub mod pr_attention;
pub mod pr_comment_state;
pub mod pr_detail_routes;
pub mod pr_drafts;
pub mod pr_fix;
pub mod pr_fix_recipe;
pub mod pr_fix_tracking;
pub mod pr_marks;
pub mod pr_viewed;
pub mod presets;
pub mod provider_quotas;
pub mod provider_settings;
pub mod provider_settings_input;
pub mod purge_loop;
pub mod remote_sessions;
mod request_project;
pub mod route_caches;
pub mod run_files;
pub mod session_elements;
pub mod session_files;
pub mod session_git_ops;
pub mod session_media;
pub mod session_routes;
pub mod session_search;
pub mod session_text_files;
pub mod session_visibility;
pub mod settings_routes;
pub mod settings_yaml;
mod skill_discovery;
pub mod slash_commands;
pub mod squad_prs;
pub mod state_rebind;
pub mod static_ui;
pub mod subscription_quotas;
pub mod template;
pub mod terminals;
pub mod ticket_flow_summary;
pub mod ticket_force;
pub mod ticket_links;
pub mod ticket_sync;
pub mod ticket_text_feed;
mod ticket_worktrees;
pub mod unified_sessions;
pub mod unity_captures;
pub mod unity_inspect;
pub mod unity_routes;
pub mod unity_status;
pub mod unreadable_documents;
pub mod update;
mod update_routes;
pub mod update_source;

#[cfg(test)]
#[path = "../tests/unit/enum_labels_tests.rs"]
mod enum_labels_tests;
