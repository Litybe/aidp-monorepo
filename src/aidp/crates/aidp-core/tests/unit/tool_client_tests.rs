use super::*;
use crate::{models::process::ScriptedOutput, process_runner::ScriptedProcessRunner};

fn runner(code: i32, stdout: &str, stderr: &str) -> ScriptedProcessRunner {
    ScriptedProcessRunner::new().with_output(ScriptedOutput {
        status_code: if cfg!(unix) { code << 8 } else { code },
        stdout: stdout.into(),
        stderr: stderr.into(),
    })
}

#[test]
fn the_leading_space_of_a_status_line_is_kept_except_by_text() {
    let runner = runner(0, " M a.rs\n", "");
    let git = ToolClient::git(&runner, Path::new("."));
    assert_eq!(git.raw(&["status"]).unwrap(), " M a.rs\n");
    assert_eq!(git.optional(&["status"]).as_deref(), Some(" M a.rs"));
    assert_eq!(git.text(&["status"]).unwrap(), "M a.rs");
}

#[test]
fn a_failure_names_the_command_and_carries_stderr() {
    let runner = runner(1, "ignored", "no such ref\n");
    let gh = ToolClient::gh(&runner);
    let error = gh.text(&["pr", "view"]).unwrap_err();
    assert_eq!(error.to_string(), "gh pr view failed: no such ref");
    assert_eq!(error.detail(), "no such ref");
    assert_eq!(gh.optional(&["pr"]), None);
    assert!(!gh.succeeds(&["pr"]));
    assert!(!gh.output(&["pr"]).unwrap().status.success());
}

#[test]
fn an_empty_success_is_no_optional_text() {
    let runner = runner(0, "\n", "");
    let git = ToolClient::git(&runner, Path::new("."));
    assert_eq!(git.optional(&["status"]), None);
    assert!(git.succeeds(&["status"]));
}
