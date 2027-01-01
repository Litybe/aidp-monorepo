use super::constants::report::REPORT_SCHEMA;
use super::enums::TestPlatform;
use super::{TestCounts, TriageOutcome};
use serde::{Deserialize, Serialize};

/// The `unity-tests-<platform>.json` file of one platform (schema 1).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlatformReport {
    pub schema: u32,
    pub platform: String,
    pub ok: bool,
    pub total: u64,
    pub passed: u64,
    pub skipped: u64,
    pub ko: Vec<String>,
    pub flaky: Vec<String>,
    pub known_failures: Vec<String>,
    pub infra_error: Option<String>,
    pub seconds: u64,
}

impl PlatformReport {
    /// A finished run: `ok` when no real failure is left.
    pub fn completed(
        platform: TestPlatform,
        counts: TestCounts,
        outcome: TriageOutcome,
        seconds: u64,
    ) -> Self {
        PlatformReport {
            schema: REPORT_SCHEMA,
            platform: platform.as_str().to_string(),
            ok: outcome.ko.is_empty(),
            total: counts.total,
            passed: counts.passed,
            skipped: counts.skipped,
            ko: outcome.ko,
            flaky: outcome.flaky,
            known_failures: outcome.known_failures,
            infra_error: None,
            seconds,
        }
    }

    /// A run that could not produce a result: Unity, the bridge or a file failed.
    pub fn infra(platform: TestPlatform, message: String, seconds: u64) -> Self {
        PlatformReport {
            infra_error: Some(message),
            ok: false,
            ..PlatformReport::completed(
                platform,
                TestCounts::default(),
                TriageOutcome::default(),
                seconds,
            )
        }
    }
}
