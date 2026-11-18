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
