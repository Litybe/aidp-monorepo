use super::*;
use crate::models::constants::daemon_lock::DAEMON_LOCK_FILE;

#[test]
fn a_held_lock_refuses_a_second_daemon_and_the_maintenance_commands() {
    let dir = tempfile::tempdir().unwrap();
    let daemon = DaemonLock::acquire(dir.path()).unwrap();
    let second = DaemonLock::acquire(dir.path()).unwrap_err();
    assert!(format!("{second:#}").contains("daemon is running"));
    let maintenance = DaemonLock::exclusive(dir.path()).unwrap_err();
    assert!(format!("{maintenance:#}").contains("stop it first"));
    drop(daemon);
}

#[test]
fn the_lock_is_released_when_the_holder_goes_away() {
    let dir = tempfile::tempdir().unwrap();
    drop(DaemonLock::acquire(dir.path()).unwrap());
    let maintenance = DaemonLock::exclusive(dir.path()).unwrap();
    assert!(DaemonLock::acquire(dir.path()).is_err());
    drop(maintenance);
    assert!(DaemonLock::acquire(dir.path()).is_ok());
}

#[test]
fn a_stale_lock_file_without_a_holder_does_not_block() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join(DAEMON_LOCK_FILE), [0xff, 0xfe, b'x']).unwrap();
    assert!(DaemonLock::exclusive(dir.path()).is_ok());
}

#[test]
fn a_lock_that_cannot_be_opened_fails_closed() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join(DAEMON_LOCK_FILE)).unwrap();
    assert!(DaemonLock::exclusive(dir.path()).is_err());
    assert!(DaemonLock::exclusive(&dir.path().join("missing-dir")).is_err());
}
