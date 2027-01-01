//! The Hermes Agent CLI (`hermes`) provider: argv, env, one-prompt turns and the stream translator behind `aidp-agents`.
//!
//! The CLI contract (`hermes chat --oneshot --format stream-json`) comes from the official docs and
//! is NOT yet verified against a real install; the fixtures are doc-derived.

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
pub mod models;
