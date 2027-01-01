//! Locks that survive poisoning: a panicking thread must not take the daemon down with it.

use std::sync::{
    LockResult, Mutex, MutexGuard, RwLock, RwLockReadGuard, RwLockWriteGuard, TryLockError,
};

fn recover_as<Protected, Guard>(result: LockResult<Guard>) -> Guard {
    result.unwrap_or_else(|poisoned| {
        tracing::warn!(
            mutex = std::any::type_name::<Protected>(),
            "recovered poisoned mutex"
        );
        poisoned.into_inner()
    })
}

/// The value of a lock operation that has no helper here: `Condvar` waits, `into_inner`, `get_mut`.
pub fn recover<Guard>(result: LockResult<Guard>) -> Guard {
    recover_as::<Guard, Guard>(result)
}

#[expect(clippy::disallowed_methods, reason = "the helper the ban points to")]
pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    recover_as::<T, _>(mutex.lock())
}

/// `None` only while another thread holds the mutex.
pub fn try_lock<T>(mutex: &Mutex<T>) -> Option<MutexGuard<'_, T>> {
    match mutex.try_lock() {
        Ok(guard) => Some(guard),
        Err(TryLockError::Poisoned(poisoned)) => Some(recover_as::<T, _>(Err(poisoned))),
        Err(TryLockError::WouldBlock) => None,
    }
}

#[expect(clippy::disallowed_methods, reason = "the helper the ban points to")]
pub fn read<T>(lock: &RwLock<T>) -> RwLockReadGuard<'_, T> {
    recover_as::<T, _>(lock.read())
}

#[expect(clippy::disallowed_methods, reason = "the helper the ban points to")]
pub fn write<T>(lock: &RwLock<T>) -> RwLockWriteGuard<'_, T> {
    recover_as::<T, _>(lock.write())
}

#[cfg(test)]
#[path = "../tests/unit/sync_tests.rs"]
mod tests;
