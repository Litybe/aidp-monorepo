//! Pure assembly of a pull request test report from the files of a CI run.

use crate::error::UnityError;
use crate::models::constants::nunit::RESULT_INCONCLUSIVE;
use crate::models::constants::pr_tests::{MESSAGE_MAX_CHARS, SCENARIO_PATTERN};
use crate::models::constants::workflow::{CONCLUSION_SUCCESS, STATUS_COMPLETED};
use crate::models::enums::TestPlatform;
use crate::models::{
    NunitCase, PlatformReport, PrPlatformReport, PrScenarioResult, PrTestFailure, PrTestsInput,
    PrTestsReport,
};
use crate::nunit::parse_nunit_cases;
use regex::Regex;
use std::collections::BTreeMap;
use std::sync::OnceLock;

fn scenario_regex() -> &'static Regex {
    static CELL: OnceLock<Regex> = OnceLock::new();
    CELL.get_or_init(|| Regex::new(SCENARIO_PATTERN).expect("static scenario pattern"))
}

/// The report: names and counts from the platform JSON files, messages and scenarios from the
/// first-pass XML files (`<platform>.xml`; rerun files are not read).
pub fn assemble(input: PrTestsInput) -> Result<PrTestsReport, UnityError> {
    let cases: BTreeMap<&str, Vec<NunitCase>> = input
        .logs
        .iter()
        .flatten()
        .map(|(stem, xml)| (stem.as_str(), parse_nunit_cases(xml)))
        .collect();
    let mut platforms = Vec::new();
    let mut scenarios = Vec::new();
    for text in input.reports.values() {
        let report: PlatformReport = serde_json::from_str(text)?;
        let first_pass = cases
            .get(report.platform.as_str())
            .map(Vec::as_slice)
            .unwrap_or_default();
        scenarios.extend(
            first_pass
                .iter()
                .filter_map(|case| scenario_of(case, &input.issues)),
        );
        platforms.push(platform_of(report, first_pass));
    }
    let passed = input.run.as_ref().is_some_and(|run| {
        run.up_to_date && run.status == STATUS_COMPLETED && run.conclusion == CONCLUSION_SUCCESS
    }) && platforms.iter().all(|platform| platform.ok)
        && TestPlatform::All.expand().iter().all(|wanted| {
            platforms
                .iter()
                .any(|found| found.platform == wanted.as_str() && found.total > 0)
        });
    Ok(PrTestsReport {
        pr: input.pr,
        head_sha: input.head_sha,
        run: input.run,
        passed,
        platforms,
        scenarios,
        logs_available: input.logs.is_some_and(|logs| !logs.is_empty()),
        test_rounds: input.test_rounds,
    })
}

fn platform_of(report: PlatformReport, cases: &[NunitCase]) -> PrPlatformReport {
    let failures_of = |names: Vec<String>| -> Vec<PrTestFailure> {
        names
            .into_iter()
            .map(|name| PrTestFailure {
                message: cases
                    .iter()
                    .find(|case| case.full_name == name)
                    .and_then(|case| case.message.as_deref())
                    .map(|message| message.chars().take(MESSAGE_MAX_CHARS).collect()),
                name,
            })
            .collect()
    };
    PrPlatformReport {
        platform: report.platform,
        ok: report.ok,
        total: report.total,
        passed: report.passed,
        skipped: report.skipped,
        infra_error: report.infra_error,
        failures: failures_of(report.ko),
        flaky: failures_of(report.flaky),
        known_failures: failures_of(report.known_failures),
        inconclusive: cases
            .iter()
            .filter(|case| case.result == RESULT_INCONCLUSIVE)
            .map(|case| case.full_name.clone())
            .collect(),
    }
}

fn scenario_of(case: &NunitCase, issues: &[u64]) -> Option<PrScenarioResult> {
    let found = scenario_regex().captures(&case.full_name)?;
    let issue = found[1].parse().ok()?;
    if !issues.contains(&issue) {
        return None;
    }
    Some(PrScenarioResult {
        issue,
        criterion: found[2].parse().ok()?,
        scenario: found[0].to_string(),
        result: case.result.clone(),
    })
}

#[cfg(test)]
#[path = "../tests/unit/pr_tests_tests.rs"]
mod tests;
