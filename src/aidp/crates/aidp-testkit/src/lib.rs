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

pub mod captured_logs;
pub mod copy_tree;
pub mod env_guard;
pub mod exit_status;
#[cfg(feature = "embedder")]
pub mod fake_embedder;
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
pub mod shared_logs;
pub mod snapshot_tree;
pub mod strings;
pub mod temp_workspace;
pub mod turn_runner;
pub mod wait;
pub mod write_file;

pub use env_guard::EnvGuard;
pub use fake_git::FakeGit;
pub use fake_provider::FakeProvider;
pub use generated_ts::check_generated_ts;
pub use held_agent_runner::HeldAgentRunner;
pub use normalize::normalize;
pub use recording_writer::RecordingWriter;
pub use snapshot_tree::{snapshot_tree, tree_stamps};
pub use temp_workspace::{bound_tempdir, BoundTempDir, TempWorkspace};
