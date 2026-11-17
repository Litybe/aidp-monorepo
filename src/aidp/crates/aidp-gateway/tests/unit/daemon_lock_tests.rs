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

fn unsupported() -> std::io::Error {
    std::io::Error::from(std::io::ErrorKind::Unsupported)
}

#[test]
fn a_filesystem_without_locks_lets_the_daemon_start_unprotected_but_stops_the_maintenance() {
    let dir = tempfile::tempdir().unwrap();
    let file = std::fs::File::create(dir.path().join(DAEMON_LOCK_FILE)).unwrap();
    let daemon = DaemonLock::settle(
        file.try_clone().unwrap(),
        Err(TryLockError::Error(unsupported())),
        dir.path(),
        LockPolicy::Daemon,
    )
    .unwrap();
    assert!(!daemon.is_protected());

    let refused = DaemonLock::settle(
        file.try_clone().unwrap(),
        Err(TryLockError::Error(unsupported())),
        dir.path(),
        LockPolicy::Maintenance { force: false },
    )
    .unwrap_err();
    assert!(format!("{refused:#}").contains("--force"));

    let forced = DaemonLock::settle(
        file,
        Err(TryLockError::Error(unsupported())),
        dir.path(),
        LockPolicy::Maintenance { force: true },
    )
    .unwrap();
    assert!(!forced.is_protected());
}

#[test]
fn a_real_lock_error_other_than_unsupported_still_fails_closed_for_the_daemon() {
    let dir = tempfile::tempdir().unwrap();
    let file = std::fs::File::create(dir.path().join(DAEMON_LOCK_FILE)).unwrap();
    let denied = std::io::Error::from(std::io::ErrorKind::PermissionDenied);
    assert!(DaemonLock::settle(
        file,
        Err(TryLockError::Error(denied)),
        dir.path(),
        LockPolicy::Daemon
    )
    .is_err());
}
