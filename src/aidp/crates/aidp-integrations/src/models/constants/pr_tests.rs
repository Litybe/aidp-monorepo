//! Workflow, artifacts and comment marker of the CI tests of a pull request.

pub const DEFAULT_TEST_WORKFLOW: &str = "unity-tests.yml";
pub const REPORTS_ARTIFACT: &str = "unity-tests";
pub const LOGS_ARTIFACT: &str = "unity-tests-logs";
pub const REPORT_EXTENSION: &str = "json";
pub const LOG_EXTENSION: &str = "xml";
pub const TEST_ROUND_MARKER: &str = "<!-- unity-test round=";
pub const NO_PULL_REQUEST: &str = "pull request";
