//! The Claude Code provider: argv, stdin lines, control and stream normalizer behind `aidp-agents`.

#![cfg_attr(not(test), warn(clippy::disallowed_methods))]

pub mod claude_cost;
pub mod claude_credentials;
pub mod claude_history;
pub mod claude_login;
pub mod claude_oneshot;
pub mod claude_paths;
pub mod claude_profile;
pub mod claude_provider;
pub mod claude_quota;
pub mod claude_remote;
pub mod claude_runner;
pub mod claude_sessions;
mod claude_stdin_lines;
pub mod claude_stream;
pub mod claude_usage;
mod claude_voice;
mod mcp_provider;
pub mod models;
mod transcript;
pub mod workflow_launch;

#[cfg(test)]
#[path = "../tests/unit/enum_labels_tests.rs"]
mod enum_labels_tests;
