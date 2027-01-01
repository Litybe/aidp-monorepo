use super::enums::TestPlatform;
use super::PrTestFailure;
use serde::Serialize;

/// The results of one test platform.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PrPlatformReport {
    pub platform: TestPlatform,
    pub ok: bool,
    pub total: u64,
    pub passed: u64,
    pub skipped: u64,
    pub infra_error: Option<String>,
    pub failures: Vec<PrTestFailure>,
    pub flaky: Vec<PrTestFailure>,
    pub known_failures: Vec<PrTestFailure>,
    pub inconclusive: Vec<String>,
}
