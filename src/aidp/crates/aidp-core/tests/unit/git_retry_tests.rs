use super::*;
use crate::{models::process::ScriptedOutput, process_runner::ScriptedProcessRunner};
use std::cell::Cell;

#[test]
fn it_lock_contention_is_recognised_from_git_stderr() {
    assert!(is_lock_contention(
        "fatal: Unable to create '/r/.git/index.lock': File exists."
    ));
    assert!(is_lock_contention(
        "error: could not lock config file /r/.git/config.lock: File exists"
    ));
    assert!(!is_lock_contention(
        "fatal: 'x' is a missing but already registered worktree"
    ));
    assert!(!is_lock_contention("fatal: not a git repository"));
}

#[test]
fn a_held_lock_is_waited_out() {
    let locked = ScriptedOutput {
        status_code: if cfg!(unix) { 128 << 8 } else { 128 },
        stdout: "".into(),
        stderr: "fatal: Unable to create '/r/.git/index.lock': File exists.".into(),
    };
    let runner = ScriptedProcessRunner::new().with_output(locked);
    let waits = Cell::new(0);
    let release = |_| {
        waits.set(waits.get() + 1);
        *aidp_util::sync::lock(&runner.scripted_output) = ScriptedOutput {
            status_code: 0,
            stdout: "ok".into(),
            stderr: "".into(),
        };
    };
    let spec = ProcessSpec::new("git").args(["add", "-A"]);
    let stdout = checked_retrying(&runner, &release, &spec).unwrap();
    assert_eq!(stdout, b"ok");
    assert_eq!(waits.get(), 1);
}
