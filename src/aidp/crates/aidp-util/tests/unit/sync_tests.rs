use super::{lock, read, recover, try_lock, write};
use std::sync::{Arc, Mutex, RwLock};

fn poison(action: impl FnOnce() + Send + 'static) {
    assert!(std::thread::spawn(action).join().is_err());
}

#[test]
fn a_poisoned_mutex_still_gives_its_value() {
    let shared = Arc::new(Mutex::new(7));
    let held = Arc::clone(&shared);
    poison(move || {
        let _guard = lock(&held);
        panic!("poison");
    });
    assert!(shared.is_poisoned());
    assert_eq!(*lock(&shared), 7);
    assert_eq!(try_lock(&shared).map(|guard| *guard), Some(7));
    let taken = Arc::into_inner(shared).map(|mutex| recover(mutex.into_inner()));
    assert_eq!(taken, Some(7));
}

#[test]
fn try_lock_gives_up_on_a_held_mutex() {
    let shared = Mutex::new(());
    let _held = lock(&shared);
    assert!(try_lock(&shared).is_none());
}

#[test]
fn a_poisoned_rwlock_still_reads_and_writes() {
    let shared = Arc::new(RwLock::new(1));
    let held = Arc::clone(&shared);
    poison(move || {
        let _guard = write(&held);
        panic!("poison");
    });
    assert!(shared.is_poisoned());
    *write(&shared) = 2;
    assert_eq!(*read(&shared), 2);
}
