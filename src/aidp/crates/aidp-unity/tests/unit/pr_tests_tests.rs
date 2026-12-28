use super::*;
use crate::models::PrTestRun;

const EDIT_JSON: &str = include_str!("../fixtures/pr_tests/EditMode.json");
const PLAY_JSON: &str = include_str!("../fixtures/pr_tests/PlayMode.json");
const EDIT_XML: &str = include_str!("../fixtures/pr_tests/EditMode.xml");
const PLAY_XML: &str = include_str!("../fixtures/pr_tests/PlayMode.xml");
const EDIT: &str = "EditMode";
const PLAY: &str = "PlayMode";
const HEAD: &str = "abc";
const FAILED_MESSAGE: &str = "  scenario issue-677-ca1:\nstep 3 failed";
const INCONCLUSIVE_NAME: &str = "Tests.Editor.ProbeTests.Unsure";
const ISSUE_PREFIX_OF_ANOTHER: u64 = 22;
const SUFFIXED_SCENARIO: &str = "issue-22-ca2-wall";

fn files(edit: &str, play: &str) -> BTreeMap<String, String> {
    BTreeMap::from([
        (EDIT.to_string(), edit.to_string()),
        (PLAY.to_string(), play.to_string()),
    ])
}

fn input(reports: BTreeMap<String, String>) -> PrTestsInput {
    PrTestsInput {
        head_sha: HEAD.to_string(),
        run: Some(PrTestRun {
            status: STATUS_COMPLETED.to_string(),
            conclusion: CONCLUSION_SUCCESS.to_string(),
            head_sha: HEAD.to_string(),
            up_to_date: true,
            ..PrTestRun::default()
        }),
        reports,
        logs: Some(files(EDIT_XML, PLAY_XML)),
        ..PrTestsInput::default()
    }
}

#[test]
fn failures_carry_the_first_pass_message_and_inconclusive_names_are_listed() {
    let report = assemble(input(files(EDIT_JSON, PLAY_JSON))).unwrap();
    assert!(!report.passed);
    assert!(report.logs_available);
    assert!(report.scenarios.is_empty());
    assert_eq!(report.platforms[0].inconclusive, [INCONCLUSIVE_NAME]);
    assert_eq!(
        report.platforms[1].failures[0].message.as_deref(),
        Some(FAILED_MESSAGE)
    );
}

#[test]
fn an_issue_does_not_take_the_scenarios_of_a_longer_number() {
    let mut wanted = input(files(EDIT_JSON, PLAY_JSON));
    wanted.issues = vec![ISSUE_PREFIX_OF_ANOTHER];
    let scenarios = assemble(wanted).unwrap().scenarios;
    assert_eq!(scenarios.len(), 1);
    assert_eq!(scenarios[0].scenario, SUFFIXED_SCENARIO);
    assert_eq!(scenarios[0].criterion, 2);
}

#[test]
fn without_logs_the_names_come_from_the_json_without_message() {
    let mut without = input(files(EDIT_JSON, PLAY_JSON));
    without.logs = None;
    let report = assemble(without).unwrap();
    assert!(!report.logs_available);
    assert_eq!(report.platforms[1].failures[0].message, None);
}

#[test]
fn passed_needs_an_up_to_date_successful_run_and_every_report_ok() {
    let play_green = EDIT_JSON.replace(EDIT, PLAY);
    let green = || input(files(EDIT_JSON, &play_green));
    assert!(assemble(green()).unwrap().passed);
    let mut stale = green();
    stale.run.as_mut().unwrap().up_to_date = false;
    assert!(!assemble(stale).unwrap().passed);
    assert!(!assemble(input(BTreeMap::new())).unwrap().passed);
    let mut one_platform = green();
    one_platform.reports.remove(PLAY);
    assert!(!assemble(one_platform).unwrap().passed);
}

#[test]
fn a_long_message_is_cut() {
    let long = PLAY_XML.replace("step 3 failed", &"é".repeat(MESSAGE_MAX_CHARS));
    let mut wanted = input(files(EDIT_JSON, PLAY_JSON));
    wanted.logs = Some(files(EDIT_XML, &long));
    let report = assemble(wanted).unwrap();
    let message = report.platforms[1].failures[0].message.as_deref().unwrap();
    assert_eq!(message.chars().count(), MESSAGE_MAX_CHARS);
}
