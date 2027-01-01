//! Unity test runs (batchmode and file bridge), NUnit results, known failures and editor readiness.
//! Pure of any CLI or daemon concern: the `aidp` front ends call it.

#![cfg_attr(not(test), warn(clippy::disallowed_methods))]

pub mod assets;
pub mod batch;
pub mod bridge_file;
pub mod captures;
pub mod checkout;
pub mod ci_fold;
pub mod ci_runs;
pub mod console;
pub mod cow;
pub mod diff_alerts;
pub mod editor_bridge;
pub mod error;
pub mod focus;
pub mod git;
pub mod inspect;
pub mod known_failures;
pub mod lock;
pub mod models;
pub mod nunit;
pub mod pr_tests;
pub mod process;
pub mod project;
pub mod ready;
pub mod refresh;
pub mod report_file;
pub mod runner;
pub mod status;
pub mod sync;
pub mod triage;
pub mod wait_extensions;

pub use error::UnityError;
pub use models::enums::{TestMode, TestPlatform, UnitySyncMode};
pub use models::{
    EditorRefreshReport, PlatformReport, TestRunRequest, TestRunSummary, UnityReadyReport,
    UnityReadyRequest, UnitySyncReport, UnitySyncRequest,
};
pub use ready::ensure_ready;
pub use runner::run_tests;
pub use sync::sync_project;

#[cfg(test)]
#[path = "../tests/unit/enum_labels_tests.rs"]
mod enum_labels_tests;
