use super::*;
use std::sync::Arc;

#[test]
fn fresh_flag_is_not_set() {
    let shutdown = Shutdown::new();
    assert!(!shutdown.is_set());
}

#[test]
fn set_makes_is_set_true() {
    let shutdown = Shutdown::new();
    shutdown.set();
    assert!(shutdown.is_set());
}

#[test]
fn set_is_idempotent() {
    let shutdown = Shutdown::new();
    shutdown.set();
    shutdown.set();
    assert!(shutdown.is_set());
}

#[test]
fn arc_clone_observes_set() {
    let shutdown = Arc::new(Shutdown::new());
    let shutdown_clone = Arc::clone(&shutdown);

    assert!(!shutdown_clone.is_set());

    shutdown.set();
    assert!(shutdown_clone.is_set());
}
