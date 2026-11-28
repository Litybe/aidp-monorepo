use super::*;

#[test]
fn scripted_runner_output_returns_canned_bytes() {
    let runner = ScriptedProcessRunner::new().with_output(ScriptedOutput {
        status_code: 0,
        stdout: b"hello".to_vec(),
        stderr: Vec::new(),
    });
    let out = runner.output(&ProcessSpec::new("anything")).unwrap();
    assert_eq!(out.stdout, b"hello");
    assert!(out.status.success());
}

#[test]
fn scripted_runner_spawn_replays_stdout_on_the_fake_child() {
    let runner = ScriptedProcessRunner::new().with_spawn_stdout(b"line1\nline2\n".to_vec());
    let mut child = runner.spawn(&ProcessSpec::new("claude")).unwrap();
    let mut reader = child.take_stdout().expect("stdout must be present");
    let mut buf = String::new();
    reader.read_to_string(&mut buf).unwrap();
    assert_eq!(buf, "line1\nline2\n");
    assert_eq!(child.wait().unwrap(), 0);
}

#[test]
fn process_spec_builder_accumulates_args() {
    let spec = ProcessSpec::new("git").arg("status").arg("--porcelain");
    assert_eq!(spec.args, vec!["status", "--porcelain"]);
}

fn custom_programs() -> crate::models::programs_settings::ProgramsSettings {
    crate::models::programs_settings::ProgramsSettings {
        git: "/opt/git".to_string(),
        gh: "gh-x".to_string(),
        powershell: "pwsh".to_string(),
    }
}

#[test]
fn configured_maps_known_names_and_leaves_others() {
    let p = custom_programs();
    assert_eq!(crate::program::configured("git", &p), "/opt/git");
    assert_eq!(crate::program::configured("gh", &p), "gh-x");
    assert_eq!(crate::program::configured("powershell", &p), "pwsh");
    assert_eq!(crate::program::configured("powershell.exe", &p), "pwsh");
    assert_eq!(crate::program::configured("claude", &p), "claude");
    assert_eq!(
        crate::program::configured("/usr/bin/git", &p),
        "/usr/bin/git"
    );
}

#[test]
fn configured_keeps_original_spelling_for_default_settings() {
    let p = crate::models::programs_settings::ProgramsSettings::default();
    assert_eq!(
        crate::program::configured("powershell.exe", &p),
        "powershell.exe"
    );
    assert_eq!(crate::program::configured("git", &p), "git");
    assert_eq!(crate::program::configured("gh", &p), "gh");
}

use std::sync::Arc;
use std::time::Duration;

/// Delay the waiter may take before the test thread must get the lock.
const LOCK_ACQUIRE_DEADLINE: Duration = Duration::from_millis(500);
/// Delay the waiter may take to return once its child is killed.
const WAITER_RETURN_DEADLINE: Duration = Duration::from_secs(2);
/// Pause between two lock or completion probes in these tests.
const PROBE_INTERVAL: Duration = Duration::from_millis(10);

/// A child that sleeps for a minute, far longer than any test deadline.
fn long_running_child() -> Child {
    let mut command = if cfg!(windows) {
        let mut powershell = Command::new("powershell");
        powershell.args(["-NoProfile", "-Command", "Start-Sleep 60"]);
        powershell
    } else {
        let mut sleep = Command::new("sleep");
        sleep.arg("60");
        sleep
    };
    command
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn long-running child")
}

/// A child that exits with code 0 right away.
fn instantly_successful_child() -> Child {
    let mut command = if cfg!(windows) {
        let mut cmd = Command::new("cmd");
        cmd.args(["/C", "exit 0"]);
        cmd
    } else {
        Command::new("true")
    };
    command
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn instantly successful child")
}

#[test]
fn it_wait_for_exit_releases_the_child_lock_between_polls() {
    let child = Arc::new(Mutex::new(long_running_child()));
    let waited_child = child.clone();
    let (done_sender, done_receiver) = std::sync::mpsc::channel();
    let waiter = thread::spawn(move || {
        let code = wait_for_exit(&waited_child);
        let _ = done_sender.send(());
        code
    });

    let lock_deadline = std::time::Instant::now() + LOCK_ACQUIRE_DEADLINE;
    let mut acquired = None;
    while acquired.is_none() && std::time::Instant::now() < lock_deadline {
        acquired = child.try_lock().ok();
        if acquired.is_none() {
            thread::sleep(PROBE_INTERVAL);
        }
    }
    let mut guard = acquired.expect("the waiter must not hold the child lock across the wait");
    guard.kill().expect("kill the long-running child");
    drop(guard);

    done_receiver
        .recv_timeout(WAITER_RETURN_DEADLINE)
        .expect("the waiter must return once its child is killed");
    waiter.join().expect("waiter thread must not panic");
}

#[test]
fn it_wait_for_exit_returns_the_exit_code_of_a_successful_child() {
    let child = Mutex::new(instantly_successful_child());
    assert_eq!(wait_for_exit(&child), Some(0));
}
