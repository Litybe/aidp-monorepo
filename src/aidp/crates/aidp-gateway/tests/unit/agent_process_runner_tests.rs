use super::*;
use std::process::Command;
use std::sync::Arc;
use std::thread;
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
