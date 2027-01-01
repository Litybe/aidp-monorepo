//! The Antigravity CLI (`agy`) provider: argv, env, one-prompt turns and the stream translator behind `aidp-agents`.

#![cfg_attr(not(test), warn(clippy::disallowed_methods))]

pub mod antigravity_catalog;
pub mod antigravity_events;
pub mod antigravity_launch;
pub mod antigravity_program;
pub mod antigravity_provider;
pub mod antigravity_sessions;
mod antigravity_turns;
pub mod antigravity_usage;
pub mod models;
