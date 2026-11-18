use super::*;
use crate::models::constants::offline::OFFLINE_ENV;
use std::ffi::OsString;

#[test]
fn only_the_documented_values_turn_the_switch_on() {
    for on in ["1", "true", "TRUE", " yes ", "On"] {
        assert!(
            is_enabled_value(Some(OsString::from(on).as_os_str())),
            "{on}"
        );
    }
    for off in ["", "0", "false", "no", "off", "2"] {
        assert!(
            !is_enabled_value(Some(OsString::from(off).as_os_str())),
            "{off}"
        );
    }
    assert!(!is_enabled_value(None));
}

#[test]
fn gh_is_recognised_by_its_file_stem() {
    for gh in [
        "gh",
        "gh.exe",
        "GH.EXE",
        r"C:\Program Files\GitHub CLI\gh.exe",
        "/usr/bin/gh",
    ] {
        assert!(is_gh_program(gh), "{gh}");
    }
    for other in ["git", "ghost", "gh-extension", "claude"] {
        assert!(!is_gh_program(other), "{other}");
    }
}

#[test]
fn the_real_runner_refuses_gh_and_only_gh_while_the_switch_is_on() {
    use crate::models::process::ProcessSpec;
    use crate::process_runner::{OsProcessRunner, ProcessRunner};
    let _offline = aidp_testkit::EnvGuard::set(OFFLINE_ENV, "1");
    let refused = OsProcessRunner
        .output(&ProcessSpec::new("gh").args(vec!["api".to_string(), "user".to_string()]))
        .unwrap_err();
    assert!(refused.to_string().contains(OFFLINE_ENV), "{refused}");
    assert!(ensure_online().is_err());
    let _online = aidp_testkit::EnvGuard::unset(OFFLINE_ENV);
    assert!(ensure_online().is_ok());
}

#[test]
fn the_real_runner_refuses_git_push_fetch_and_pull_while_the_switch_is_on() {
    use crate::models::process::ProcessSpec;
    use crate::process_runner::{OsProcessRunner, ProcessRunner};
    let _offline = aidp_testkit::EnvGuard::set(OFFLINE_ENV, "1");
    let scratch = aidp_testkit::TempWorkspace::new("offline-git");
    for verb in ["push", "fetch", "pull"] {
        let mut spec = ProcessSpec::new("git").args(vec![verb.to_string()]);
        spec.cwd = Some(scratch.path().to_path_buf());
        let refused = OsProcessRunner.output(&spec).unwrap_err();
        assert!(
            refused.to_string().contains(OFFLINE_ENV),
            "{verb}: {refused}"
        );
    }
    let scratch_dir = scratch.path().to_string_lossy().to_string();
    let global_option_cases: [Vec<&str>; 4] = [
        vec!["-C", scratch_dir.as_str(), "fetch", "origin"],
        vec!["-c", "k=v", "push"],
        vec!["--git-dir=x", "-c", "k=v", "pull"],
        vec!["--work-tree", "w", "--no-pager", "fetch"],
    ];
    for case in global_option_cases {
        let spec = ProcessSpec::new("git").args(case.iter().map(|arg| arg.to_string()));
        let refused = OsProcessRunner.output(&spec).unwrap_err();
        assert!(
            refused.to_string().contains(OFFLINE_ENV),
            "{case:?}: {refused}"
        );
    }
    let status = ProcessSpec::new("git").args(["-C", scratch_dir.as_str(), "status"]);
    let not_refused = OsProcessRunner.output(&status);
    assert!(not_refused.is_ok() || !not_refused.unwrap_err().to_string().contains(OFFLINE_ENV));
    let local = OsProcessRunner
        .output(&ProcessSpec::new("git").args(vec!["--version".to_string()]))
        .unwrap();
    assert!(local.status.success());
}
