//! The Hermes Agent CLI (`hermes`) provider: argv, env, one-prompt turns and the stream translator behind `aidp-agents`.
//!
//! Sessions run on `hermes acp` by default, or one `hermes chat --oneshot` process per prompt
//! (`--format stream-json`), checked against Hermes Agent 0.23.5.

#![cfg_attr(not(test), warn(clippy::disallowed_methods))]

pub mod hermes_acp;
pub mod hermes_acp_events;
pub mod hermes_catalog;
pub mod hermes_config;
pub mod hermes_cost;
pub mod hermes_events;
pub mod hermes_launch;
pub mod hermes_program;
pub mod hermes_provider;
mod hermes_turns;
pub mod hermes_usage;
mod lenient;
pub mod models;
