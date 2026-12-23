use super::*;
use std::time::Instant;

fn long_command() -> Command {
    if cfg!(windows) {
        let mut command = Command::new("ping");
        command.args(["-n", "30", "127.0.0.1"]);
        command
    } else {
        let mut command = Command::new("sleep");
        command.arg("30");
        command
    }
}

#[test]
fn a_command_past_its_limit_is_killed_and_reported() {
    let started = Instant::now();
    let error = run(&mut long_command(), Duration::from_secs(1)).unwrap_err();
    assert!(error.to_string().contains(TIMEOUT_MESSAGE));
    assert!(started.elapsed() < Duration::from_secs(10));
}

#[test]
fn safe_archive_entries_pass() {
    assert!(ensure_safe_entries("manifest.json\nbin/\nbin/aidp.exe\nstudio/dist/a.js\n").is_ok());
}

#[test]
fn unsafe_archive_entries_are_refused() {
    for entry in [
        "/etc/x",
        "\\x",
        "../x",
        "bin/../../x",
        "bin\\..\\x",
        "C:/x",
        "bin/C:evil",
    ] {
        assert!(ensure_safe_entries(entry).is_err(), "{entry}");
    }
}
