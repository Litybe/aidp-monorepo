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

pub use crate::models::enums::{
    test_mode::TestMode, test_platform::TestPlatform, unity_sync_mode::UnitySyncMode,
};
pub use crate::models::{
    editor_refresh_report::EditorRefreshReport, platform_report::PlatformReport,
    test_run_request::TestRunRequest, test_run_summary::TestRunSummary,
    unity_ready_report::UnityReadyReport, unity_ready_request::UnityReadyRequest,
    unity_sync_report::UnitySyncReport, unity_sync_request::UnitySyncRequest,
};

#[cfg(test)]
#[path = "../tests/unit/enum_labels_tests.rs"]
mod enum_labels_tests;
