use super::*;
use aidp_testkit::{EnvGuard, TempWorkspace};
use std::fs;

const STORE: &str = r#"{"jobs":[
  {"id":"abc","name":"watchdog","schedule_display":"every 20m","enabled":true,"state":"scheduled","next_run_at":"2026-12-17T13:00:00+01:00","last_run_at":"2026-12-17T12:40:00+01:00","last_status":"ok","prompt":"never read"},
  {"id":"def","schedule_display":"0 9 * * *","enabled":false,"state":"paused"},
  {"name":"no id"}
]}"#;

#[test]
fn parses_jobs_in_order_and_skips_entries_without_id() {
    let jobs = parse_jobs(STORE).unwrap();
    assert_eq!(jobs.len(), 2);
    assert_eq!(jobs[0].name, "watchdog");
    assert_eq!(jobs[0].schedule, "every 20m");
    assert!(jobs[0].enabled);
    assert_eq!(jobs[0].last_status.as_deref(), Some("ok"));
    assert_eq!(jobs[1].name, "def");
    assert!(!jobs[1].enabled);
    assert_eq!(jobs[1].next_run_at, None);
    assert!(parse_jobs("not json").is_err());
}

#[test]
fn reads_the_store_under_the_isolated_app_data_folder() {
    let home = TempWorkspace::new("gw-cron");
    let local = home.path().join("local");
    fs::create_dir_all(local.join("hermes").join("cron")).unwrap();
    fs::write(local.join("hermes").join("cron").join("jobs.json"), STORE).unwrap();
    let local_text = local.to_string_lossy().into_owned();
    let home_text = home.path().to_string_lossy().into_owned();
    let _env = EnvGuard::with(&[
        (crate::models::constants::hermes_home::HERMES_HOME_ENV, None),
        (
            crate::models::constants::hermes_home::LOCAL_APP_DATA_ENV,
            Some(local_text.as_str()),
        ),
        (
            crate::models::constants::hermes_home::USER_PROFILE_ENV,
            Some(home_text.as_str()),
        ),
        (
            crate::models::constants::hermes_home::HOME_ENV,
            Some(home_text.as_str()),
        ),
    ]);
    assert_eq!(list_jobs().len(), 2);
    fs::remove_file(local.join("hermes").join("cron").join("jobs.json")).unwrap();
    assert!(list_jobs().is_empty());
}

#[test]
fn id_validation_refuses_options_and_unsafe_characters() {
    for good in ["abc", "a1b2-c3", "job_1.x"] {
        assert!(is_valid_id(good), "{good}");
    }
    for bad in [
        "",
        "-x",
        "--help",
        "a b",
        "a;b",
        "a/b",
        "a\"b",
        &"x".repeat(MAX_ID_LEN + 1),
    ] {
        assert!(!is_valid_id(bad), "{bad}");
    }
}

#[test]
fn a_job_id_is_never_a_dot_entry() {
    assert!(!is_valid_id("."));
    assert!(!is_valid_id(".."));
    assert!(is_valid_id("_a.b-c"));
}

#[test]
fn the_host_runner_runs_the_binary_aidp_hermes_bin_names() {
    let home = TempWorkspace::new("gw-cron-bin");
    fs::create_dir_all(home.path().join("cron")).unwrap();
    fs::write(home.path().join("cron").join("jobs.json"), STORE).unwrap();
    let binary = home.path().join("my-hermes");
    fs::write(&binary, "").unwrap();
    let home_text = home.path().to_string_lossy().into_owned();
    let binary_text = binary.to_string_lossy().into_owned();
    let _env = EnvGuard::with(&[
        (
            crate::models::constants::hermes_home::HERMES_HOME_ENV,
            Some(home_text.as_str()),
        ),
        (HERMES_BIN_ENV, Some(binary_text.as_str())),
    ]);
    let runner = aidp_testkit::scripted_runner::ScriptedRunner::new();
    let _installed = aidp_core::host_runner::install(runner.runner());

    set_enabled("abc", false).expect("paused");

    assert_eq!(runner.specs()[0].program, binary_text);
}
