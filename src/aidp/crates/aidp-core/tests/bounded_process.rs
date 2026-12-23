//! Bounded runs against real processes.

use aidp_core::bounded_process::run_bounded;
use std::process::Command;
use std::time::{Duration, Instant};

const SHORT: Duration = Duration::from_millis(300);
const LONG: Duration = Duration::from_secs(20);
const STOPPED_BEFORE: Duration = Duration::from_secs(12);

fn shell(windows: &str, unix: &str) -> Command {
    let (program, flag, script) = if cfg!(windows) {
        ("cmd", "/C", windows)
    } else {
        ("sh", "-c", unix)
    };
    let mut command = Command::new(program);
    command.args([flag, script]);
    command
}

#[test]
fn a_quick_command_gives_its_code_and_both_streams() {
    let mut command = shell(
        "echo out& echo err>&2& exit 3",
        "echo out; echo err >&2; exit 3",
    );
    let output = run_bounded(&mut command, LONG).unwrap();
    assert_eq!(output.code, Some(3));
    assert!(!output.success() && !output.timed_out());
    assert_eq!(output.stdout_text().trim(), "out");
    assert_eq!(output.stderr_text().trim(), "err");
}

#[test]
fn past_the_limit_the_children_are_stopped_too_and_the_output_so_far_is_kept() {
    let started = Instant::now();
    let mut command = shell(
        "echo first& ping -n 30 127.0.0.1",
        "echo first; sleep 30; echo last",
    );
    let output = run_bounded(&mut command, SHORT).unwrap();
    assert!(output.timed_out());
    assert!(output.stdout_text().contains("first"));
    assert!(started.elapsed() < STOPPED_BEFORE);
}

#[test]
fn an_absent_program_is_an_error() {
    assert!(run_bounded(&mut Command::new("aidp-no-such-program"), SHORT).is_err());
}
