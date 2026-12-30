//! Folds the JSONL events of one platform into its progress. Pure.

use crate::models::constants::ci_tests::{MILLIS_PER_SECOND, STALE_MILLIS};
use crate::models::enums::{CiProgressEvent, CiTestStatus, TestPlatform};
use crate::models::{
    CiCurrentTest, CiListedTest, CiPlatformFold, CiPlatformProgress, CiTestProgress,
};
use aidp_util::time::iso_of_millis;
use std::collections::{HashMap, HashSet};

#[derive(Default)]
struct Fold {
    tests: Vec<CiTestProgress>,
    positions: HashMap<String, usize>,
    failed_once: HashSet<usize>,
    current: Option<(String, i64)>,
    first_at: Option<i64>,
    last_at: Option<i64>,
    finished: bool,
}

impl Fold {
    /// Only the first list counts: a rerun announces a subset of it.
    fn list(&mut self, listed: Vec<CiListedTest>) {
        if !self.tests.is_empty() {
            return;
        }
        for test in listed {
            if self.positions.contains_key(&test.name) {
                continue;
            }
            self.positions.insert(test.name.clone(), self.tests.len());
            self.tests.push(CiTestProgress {
                name: test.name,
                group: test.group,
                status: CiTestStatus::Pending,
                seconds: 0.0,
                message: None,
                stack: None,
                flaky: false,
            });
        }
    }

    fn apply(&mut self, event: CiProgressEvent) {
        let at = match event {
            CiProgressEvent::RunStarted { at, tests } => {
                self.list(tests);
                self.finished = false;
                at
            }
            CiProgressEvent::TestStarted { at, name } => {
                if let Some(&position) = self.positions.get(&name) {
                    self.tests[position].status = CiTestStatus::Running;
                    self.current = Some((name, at));
                }
                at
            }
            CiProgressEvent::TestFinished {
                at,
                name,
                status,
                seconds,
                message,
                stack,
            } => {
                if let Some(&position) = self.positions.get(&name) {
                    let test = &mut self.tests[position];
                    test.status = status;
                    test.seconds = seconds;
                    if status == CiTestStatus::Failed {
                        self.failed_once.insert(position);
                        test.message = message;
                        test.stack = stack;
                    }
                    test.flaky =
                        status == CiTestStatus::Passed && self.failed_once.contains(&position);
                }
                if self
                    .current
                    .as_ref()
                    .is_some_and(|(running, _)| *running == name)
                {
                    self.current = None;
                }
                at
            }
            CiProgressEvent::RunFinished { at } => {
                self.finished = true;
                self.current = None;
                at
            }
        };
        self.first_at.get_or_insert(at);
        self.last_at = Some(at);
    }

    fn count(&self, status: CiTestStatus) -> u32 {
        self.tests
            .iter()
            .filter(|test| test.status == status)
            .count() as u32
    }
}

/// An unreadable line, the incomplete last one included, is ignored.
pub fn fold_progress(platform: TestPlatform, text: &str, now_millis: i64) -> CiPlatformFold {
    let mut fold = Fold::default();
    text.lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .for_each(|event| fold.apply(event));
    let seconds = match (fold.first_at, fold.last_at) {
        (Some(first), Some(last)) => {
            let live = !fold.finished && now_millis - last <= STALE_MILLIS;
            let end = if live { now_millis } else { last };
            (end - first) as f64 / MILLIS_PER_SECOND
        }
        _ => 0.0,
    };
    let progress = CiPlatformProgress {
        platform: platform.as_str().to_string(),
        total: fold.tests.len() as u32,
        passed: fold.count(CiTestStatus::Passed),
        failed: fold.count(CiTestStatus::Failed),
        skipped: fold.count(CiTestStatus::Skipped),
        current: fold.current.take().and_then(|(name, at)| {
            iso_of_millis(at).map(|started_at| CiCurrentTest { name, started_at })
        }),
        finished: fold.finished,
        seconds,
        previous_seconds: None,
        tests: fold.tests,
    };
    CiPlatformFold {
        progress,
        last_at: fold.last_at,
    }
}

#[cfg(test)]
#[path = "../tests/unit/ci_fold_tests.rs"]
mod tests;
