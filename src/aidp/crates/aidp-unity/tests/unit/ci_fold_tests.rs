use super::fold_progress;
use crate::models::constants::ci_tests::STALE_MILLIS;
use crate::{models::enums::CiTestStatus, TestPlatform};

const FIRST_RUN: &str = include_str!("../fixtures/ci_tests/first_run.jsonl");
const RERUN: &str = include_str!("../fixtures/ci_tests/rerun.jsonl");
const FIRST_TEST: &str = "Game.Tests.A";
const SECOND_TEST: &str = "Game.Tests.B";

#[test]
fn a_running_file_ignores_its_incomplete_last_line() {
    let fold = fold_progress(TestPlatform::EditMode, FIRST_RUN, 5_000);
    let progress = fold.progress;
    assert_eq!(
        (progress.total, progress.failed, progress.passed),
        (2, 1, 0)
    );
    assert_eq!(progress.tests[1].status, CiTestStatus::Running);
    assert_eq!(
        progress.current.map(|current| current.name),
        Some(SECOND_TEST.to_string())
    );
    assert!(!progress.finished);
    assert_eq!(progress.seconds, 4.0);
    assert_eq!(fold.last_at, Some(3_000));
}

#[test]
fn a_rerun_replaces_the_status_and_keeps_the_list() {
    let text = format!("{FIRST_RUN}\n{RERUN}");
    let progress = fold_progress(TestPlatform::EditMode, &text, STALE_MILLIS).progress;
    assert_eq!(
        (progress.total, progress.failed, progress.passed),
        (2, 0, 1)
    );
    let first = &progress.tests[0];
    assert_eq!(first.name, FIRST_TEST);
    assert_eq!(first.status, CiTestStatus::Passed);
    assert!(first.flaky);
    assert!(progress.finished);
    assert!(progress.current.is_none());
    assert_eq!(progress.seconds, 7.0);
}
