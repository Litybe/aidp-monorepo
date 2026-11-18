//! The state database handle: one connection behind a mutex.

use crate::migrations::{migrate, schema_version};
use crate::models::constants::pragmas::*;
use crate::paths::db_path;
use crate::plain_migration::migrate_plain_paths;
use crate::plain_path::plain_path;
use anyhow::Context;
use rusqlite::{Connection, Transaction, TransactionBehavior};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, Weak};
use std::time::Duration;

static REGISTRY: OnceLock<Mutex<HashMap<PathBuf, Weak<StateDb>>>> = OnceLock::new();

/// Handle on the state database; reads and writes share its single connection.
pub struct StateDb {
    connection: Mutex<Connection>,
    path: Option<PathBuf>,
    ready_keys: Mutex<HashSet<String>>,
    reads: AtomicU64,
    writes: AtomicU64,
}

impl StateDb {
    /// Opens (creating folder, file and schema) the database file at `path`.
    pub fn open(path: &Path) -> anyhow::Result<StateDb> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("creating {}", parent.display()))?;
        }
        let connection = Connection::open(path)
            .with_context(|| format!("opening the state database {}", path.display()))?;
        Self::prepare(connection, Some(plain_path(path)))
    }

    /// Opens `<state_dir>/state.db`.
    pub fn open_in(state_dir: &Path) -> anyhow::Result<StateDb> {
        Self::open(&db_path(state_dir))
    }

    /// An in-memory database, for tests.
    pub fn open_in_memory() -> anyhow::Result<StateDb> {
        Self::prepare(Connection::open_in_memory()?, None)
    }

    /// The process-wide handle for `path`: the same `Arc` while one is alive, a fresh one after.
    pub fn shared(path: &Path) -> anyhow::Result<Arc<StateDb>> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("creating {}", parent.display()))?;
        }
        let key = canonical_key(path)?;
        let registry = REGISTRY.get_or_init(|| Mutex::new(HashMap::new()));
        let mut handles = registry
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        handles.retain(|_, handle| handle.strong_count() > 0);
        if let Some(existing) = handles.get(&key).and_then(Weak::upgrade) {
            return Ok(existing);
        }
        let handle = Arc::new(Self::open(&key)?);
        handles.insert(key, Arc::downgrade(&handle));
        Ok(handle)
    }

    fn prepare(mut connection: Connection, path: Option<PathBuf>) -> anyhow::Result<StateDb> {
        connection.busy_timeout(Duration::from_millis(BUSY_TIMEOUT_MS))?;
        connection.pragma_update(None, PRAGMA_JOURNAL_MODE, JOURNAL_MODE_WAL)?;
        connection.pragma_update(None, PRAGMA_SYNCHRONOUS, SYNCHRONOUS_NORMAL)?;
        connection.pragma_update(None, PRAGMA_FOREIGN_KEYS, true)?;
        connection.pragma_update(None, PRAGMA_CACHE_SIZE, CACHE_SIZE_KIB_NEGATIVE)?;
        connection.pragma_update(None, PRAGMA_MMAP_SIZE, MMAP_SIZE_BYTES)?;
        connection.pragma_update(None, PRAGMA_JOURNAL_SIZE_LIMIT, JOURNAL_SIZE_LIMIT_BYTES)?;
        migrate(&mut connection)?;
        migrate_plain_paths(&mut connection)?;
        #[cfg(feature = "statement-trace")]
        crate::statement_trace::install(&connection);
        Ok(StateDb {
            connection: Mutex::new(connection),
            path,
            ready_keys: Mutex::new(HashSet::new()),
            reads: AtomicU64::new(0),
            writes: AtomicU64::new(0),
        })
    }

    fn lock(&self) -> MutexGuard<'_, Connection> {
        self.connection
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Path of the database file; `None` for an in-memory database.
    pub fn file_path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// True once `mark_ready` recorded `key` on this handle: a check already done for it.
    pub fn is_ready(&self, key: &str) -> bool {
        self.ready_keys
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .contains(key)
    }

    /// Records that the check named `key` succeeded on this handle, so callers skip it next time.
    pub fn mark_ready(&self, key: &str) {
        self.ready_keys
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .insert(key.to_string());
    }

    /// Schema version stored in the database.
    pub fn schema_version(&self) -> anyhow::Result<usize> {
        schema_version(&self.lock())
    }

    /// How many reads and write transactions this handle ran since it opened, in that order.
    /// Tests compare two readings to prove a code path is silent.
    pub fn io_counts(&self) -> (u64, u64) {
        (
            self.reads.load(Ordering::Relaxed),
            self.writes.load(Ordering::Relaxed),
        )
    }

    /// Runs a read on the shared connection.
    pub fn read<T>(
        &self,
        work: impl FnOnce(&Connection) -> anyhow::Result<T>,
    ) -> anyhow::Result<T> {
        self.reads.fetch_add(1, Ordering::Relaxed);
        work(&self.lock())
    }

    /// Runs `work` in an IMMEDIATE transaction, committed on `Ok` and rolled back on `Err`.
    pub fn write<T>(
        &self,
        work: impl FnOnce(&Transaction) -> anyhow::Result<T>,
    ) -> anyhow::Result<T> {
        self.writes.fetch_add(1, Ordering::Relaxed);
        let mut connection = self.lock();
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let value = work(&transaction)?;
        transaction.commit()?;
        Ok(value)
    }
}

fn canonical_key(path: &Path) -> anyhow::Result<PathBuf> {
    if let Ok(canonical) = path.canonicalize() {
        return Ok(plain_path(&canonical));
    }
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let name = path
        .file_name()
        .with_context(|| format!("{} has no file name", path.display()))?;
    Ok(plain_path(&parent.canonicalize()?).join(name))
}

#[cfg(test)]
#[path = "../tests/unit/db_tests.rs"]
mod tests;
