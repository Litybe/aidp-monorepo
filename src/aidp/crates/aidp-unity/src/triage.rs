//! Sorts failed tests into ko, flaky and known failures, rerunning a few of them by name.

use crate::error::UnityError;
use crate::known_failures::split_known_failures;
use crate::models::constants::report::FLAKY_MAX_FAILURES;
use crate::models::TriageOutcome;
use std::collections::HashSet;

/// Known failures are set apart. With 1 to `FLAKY_MAX_FAILURES` other failures, up to
/// `max_reruns` targeted reruns: a test that passes once is flaky, one that always fails is ko.
pub fn triage<F>(
    failed: &[String],
    known: &HashSet<String>,
    max_reruns: u32,
    mut rerun: F,
) -> Result<TriageOutcome, UnityError>
where
    F: FnMut(&[String]) -> Result<Vec<String>, UnityError>,
{
    let (mut pending, known_failures) = split_known_failures(failed, known);
    let mut flaky = Vec::new();
    if (1..=FLAKY_MAX_FAILURES).contains(&pending.len()) {
        for _ in 0..max_reruns {
            if pending.is_empty() {
                break;
            }
            let still_failing: HashSet<String> = rerun(&pending)?.into_iter().collect();
            let (failing, passing): (Vec<String>, Vec<String>) = pending
                .into_iter()
                .partition(|name| still_failing.contains(name));
            flaky.extend(passing);
            pending = failing;
        }
    }
    Ok(TriageOutcome {
        ko: pending,
        flaky,
        known_failures,
    })
}

#[cfg(test)]
#[path = "../tests/unit/triage_tests.rs"]
mod tests;
