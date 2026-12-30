//! Live progress of the Unity tests a CI run executes.

/// The JSONL file the Editor package appends its test events to.
pub const PROGRESS_ENV: &str = "AIDP_TEST_PROGRESS";
pub const RUN_ID_ENV: &str = "GITHUB_RUN_ID";
/// Source branch of a pull request run, where `GITHUB_REF_NAME` is `<pr>/merge`.
pub const HEAD_REF_ENV: &str = "GITHUB_HEAD_REF";
pub const REF_NAME_ENV: &str = "GITHUB_REF_NAME";
pub const REPOSITORY_ENV: &str = "GITHUB_REPOSITORY";
pub const SERVER_URL_ENV: &str = "GITHUB_SERVER_URL";
pub const HOME_AIDP_FOLDER: &str = ".aidp";
pub const CI_TESTS_FOLDER: &str = "ci-tests";
pub const RUN_FILE: &str = "run.json";
pub const PROGRESS_EXTENSION: &str = "jsonl";
pub const KEPT_RUNS: usize = 10;
/// Without any write for this long, an unfinished run is interrupted.
pub const STALE_MILLIS: i64 = 600_000;
pub const MILLIS_PER_SECOND: f64 = 1000.0;
