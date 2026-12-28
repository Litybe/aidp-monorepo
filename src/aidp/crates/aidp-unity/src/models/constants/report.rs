//! Shape of the per-platform report and the default knobs of a test run.

pub const REPORT_SCHEMA: u32 = 1;
pub const REPORT_FILE_PREFIX: &str = "unity-tests-";
pub const REPORT_FILE_EXTENSION: &str = "json";
pub const FLAKY_MAX_FAILURES: usize = 5;
pub const DEFAULT_MAX_FLAKY_RERUNS: u32 = 2;
pub const DEFAULT_TIMEOUT_SECONDS: u64 = 1800;
pub const DEFAULT_POLL_MILLIS: u64 = 3000;
/// `infra_error` of a run whose filter matched nothing on any platform.
pub const NO_TEST_RAN: &str = "no test ran: the filter matches nothing";
pub const KNOWN_FAILURES_COMMENT: char = '#';
