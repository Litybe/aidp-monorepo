//! A test toolkit for AIDP crates.
//!
//! This crate provides utilities for writing isolated, reproducible tests:
//! - `TempWorkspace`: Temporary directory with automatic cleanup
//! - `EnvGuard`: Process-wide environment variable management
//! - `snapshot_tree`: Directory tree snapshots for dry-run verification
//! - `normalize`: Normalize command output for snapshot comparison
//! - `FakeGit`: In-memory `git` behind the `ProcessRunner` and `Git` ports
//! - `HeldAgentRunner`: `FakeGit` plus a `claude` that stays alive until killed
//! - `scripted_runner::ScriptedRunner`: canned replies behind the `ProcessRunner` port

pub mod env_guard;
pub mod fake_git;
pub mod fake_http;
pub mod fake_provider;
pub mod fake_provider_script;
pub mod fixtures;
pub mod generated_ts;
pub mod held_agent_runner;
pub mod hermetic;
pub mod models;
pub mod normalize;
pub mod recording_writer;
pub mod scripted_child;
pub mod scripted_runner;
pub mod snapshot_tree;
pub mod temp_workspace;

pub use env_guard::EnvGuard;
pub use fake_git::FakeGit;
pub use fake_provider::FakeProvider;
pub use generated_ts::check_generated_ts;
pub use held_agent_runner::HeldAgentRunner;
pub use normalize::normalize;
pub use recording_writer::RecordingWriter;
pub use snapshot_tree::{snapshot_tree, tree_stamps};
pub use temp_workspace::{bound_tempdir, BoundTempDir, TempWorkspace};
