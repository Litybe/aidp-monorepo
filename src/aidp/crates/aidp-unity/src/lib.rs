//! Unity test runs (batchmode and file bridge), NUnit results, known failures and editor readiness.
//! Pure of any CLI or daemon concern: the `aidp` front ends call it.

pub mod batch;
pub mod bridge_file;
pub mod editor_bridge;
pub mod error;
pub mod git;
pub mod known_failures;
pub mod models;
pub mod nunit;
pub mod process;
pub mod ready;
pub mod report_file;
pub mod runner;
pub mod sync;
pub mod triage;

pub use error::UnityError;
pub use models::enums::{TestMode, TestPlatform, UnitySyncMode};
pub use models::{
    EditorRefreshReport, PlatformReport, TestRunRequest, TestRunSummary, UnityReadyReport,
    UnityReadyRequest, UnitySyncReport, UnitySyncRequest,
};
pub use ready::ensure_ready;
pub use runner::run_tests;
pub use sync::sync_project;
