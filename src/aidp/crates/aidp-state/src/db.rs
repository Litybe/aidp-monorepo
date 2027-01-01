//! The state database handle: one connection behind a mutex.

use crate::migrations::{migrate, schema_version};
use crate::models::constants::pragmas::*;
use crate::models::constants::sql_functions::SQL_UNICODE_LOWER;
use crate::paths::db_path;
use crate::plain_migration::migrate_plain_paths;
use crate::plain_path::plain_path;
use crate::session_paths_migration::migrate_session_paths;
use anyhow::Context;
use rusqlite::functions::FunctionFlags;
use rusqlite::{Connection, OpenFlags, Transaction, TransactionBehavior};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, Weak};
use std::time::{Duration, Instant};

static REGISTRY: OnceLock<Mutex<HashMap<PathBuf, Weak<StateDb>>>> = OnceLock::new();

/// Adds the SQL functions of the daemon to `connection`.
fn register_functions(connection: &Connection) -> rusqlite::Result<()> {
    connection.create_scalar_function(
        SQL_UNICODE_LOWER,
        1,
        FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC,
        |context| {
            let text: Option<String> = context.get(0)?;
            Ok(text.map(|text| text.to_lowercase()))
        },
    )
}

/// Handle on the state database; file-backed reads use pooled read-only connections under WAL.
pub struct StateDb {
    connection: Mutex<Connection>,
    readers: Mutex<Vec<Connection>>,
    path: Option<PathBuf>,
    throwaway: bool,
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
        Self::prepare(connection, Some(plain_path(path)), false)
    }

    /// Opens `<state_dir>/state.db`.
    pub fn open_in(state_dir: &Path) -> anyhow::Result<StateDb> {
        Self::open(&db_path(state_dir))
    }

    /// An in-memory database, for tests.
    pub fn open_in_memory() -> anyhow::Result<StateDb> {
        Self::prepare(Connection::open_in_memory()?, None, false)
    }

    /// The process-wide handle for `path`: the same `Arc` while one is alive, a fresh one after.
    pub fn shared(path: &Path) -> anyhow::Result<Arc<StateDb>> {
        Self::shared_by(path, Self::open)
    }

    /// [`shared`](Self::shared) for a database deleted after use: it never waits for the disk.
    pub(crate) fn shared_throwaway(path: &Path) -> anyhow::Result<Arc<StateDb>> {
        Self::shared_by(path, |key| {
            Self::prepare(Connection::open(key)?, Some(plain_path(key)), true)
        })
    }

    fn shared_by(
        path: &Path,
        open: impl FnOnce(&Path) -> anyhow::Result<StateDb>,
    ) -> anyhow::Result<Arc<StateDb>> {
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
        let handle = Arc::new(open(&key)?);
        handles.insert(key, Arc::downgrade(&handle));
        Ok(handle)
    }

    fn prepare(
        mut connection: Connection,
        path: Option<PathBuf>,
        throwaway: bool,
    ) -> anyhow::Result<StateDb> {
        connection.busy_timeout(Duration::from_millis(BUSY_TIMEOUT_MS))?;
        if throwaway {
            connection.pragma_update(None, PRAGMA_SYNCHRONOUS, SYNCHRONOUS_OFF)?;
        }
        Self::enable_wal(&connection)?;
        if !throwaway {
            connection.pragma_update(None, PRAGMA_SYNCHRONOUS, SYNCHRONOUS_NORMAL)?;
        }
        connection.pragma_update(None, PRAGMA_FOREIGN_KEYS, true)?;
        connection.pragma_update(None, PRAGMA_CACHE_SIZE, CACHE_SIZE_KIB_NEGATIVE)?;
        connection.pragma_update(None, PRAGMA_MMAP_SIZE, MMAP_SIZE_BYTES)?;
        connection.pragma_update(None, PRAGMA_JOURNAL_SIZE_LIMIT, JOURNAL_SIZE_LIMIT_BYTES)?;
        register_functions(&connection)?;
        migrate(&mut connection)?;
        migrate_plain_paths(&mut connection)?;
        migrate_session_paths(&mut connection)?;
        #[cfg(feature = "statement-trace")]
        crate::statement_trace::install(&mut connection)?;
        Ok(StateDb {
            connection: Mutex::new(connection),
            readers: Mutex::new(Vec::new()),
            path,
            throwaway,
            ready_keys: Mutex::new(HashSet::new()),
            reads: AtomicU64::new(0),
            writes: AtomicU64::new(0),
        })
    }

    /// Switches to WAL; SQLite reports `SQLITE_BUSY` without waiting when two connections convert
    /// a brand-new file at once, so the switch is retried for as long as the busy timeout.
    fn enable_wal(connection: &Connection) -> anyhow::Result<()> {
        let deadline = Instant::now() + Duration::from_millis(BUSY_TIMEOUT_MS);
        loop {
            match connection.pragma_update(None, PRAGMA_JOURNAL_MODE, JOURNAL_MODE_WAL) {
                Err(rusqlite::Error::SqliteFailure(error, _))
                    if error.code == rusqlite::ErrorCode::DatabaseBusy
                        && Instant::now() < deadline =>
                {
                    std::thread::sleep(Duration::from_millis(WAL_RETRY_SLEEP_MS));
                }
                other => return Ok(other?),
            }
        }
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

    /// Folds the `-wal` file into the database and truncates it, so a clean stop leaves no
    /// write-ahead log behind. A no-op for an in-memory database; when a reader in another
    /// process keeps part of the log busy the log stays and the next open folds it.
    pub fn checkpoint(&self) -> anyhow::Result<()> {
        self.checkpoint_within(Duration::from_millis(BUSY_TIMEOUT_MS))
    }

    /// [`checkpoint`](Self::checkpoint) waiting at most `wait` for another connection to let go.
    pub fn checkpoint_within(&self, wait: Duration) -> anyhow::Result<()> {
        if self.path.is_none() {
            return Ok(());
        }
        self.clear_readers();
        let connection = self.lock();
        connection.busy_timeout(wait)?;
        let outcome = connection.query_row(WAL_CHECKPOINT_TRUNCATE, [], |row| row.get::<_, i64>(0));
        connection.busy_timeout(Duration::from_millis(BUSY_TIMEOUT_MS))?;
        outcome?;
        Ok(())
    }

    /// Rebuilds the file without its free pages, refreshes the planner statistics and folds the
    /// log. Needs the database to itself: callers hold the daemon lock first.
    pub fn compact(&self) -> anyhow::Result<()> {
        self.clear_readers();
        self.lock().execute_batch(COMPACT_STATEMENTS)?;
        self.checkpoint()
    }

    /// True once this handle ran a write transaction.
    pub fn has_written(&self) -> bool {
        self.writes.load(Ordering::Relaxed) > 0
    }

    fn open_reader(&self, path: &Path) -> anyhow::Result<Connection> {
        let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let connection = Connection::open_with_flags(path, flags)
            .with_context(|| format!("opening a read connection on {}", path.display()))?;
        connection.busy_timeout(Duration::from_millis(BUSY_TIMEOUT_MS))?;
        let sync_level = if self.throwaway {
            SYNCHRONOUS_OFF
        } else {
            SYNCHRONOUS_NORMAL
        };
        connection.pragma_update(None, PRAGMA_SYNCHRONOUS, sync_level)?;
        connection.pragma_update(None, PRAGMA_FOREIGN_KEYS, true)?;
        connection.pragma_update(None, PRAGMA_CACHE_SIZE, CACHE_SIZE_KIB_NEGATIVE)?;
        connection.pragma_update(None, PRAGMA_MMAP_SIZE, MMAP_SIZE_BYTES)?;
        connection.pragma_update(None, PRAGMA_JOURNAL_SIZE_LIMIT, JOURNAL_SIZE_LIMIT_BYTES)?;
        connection.pragma_update(None, PRAGMA_QUERY_ONLY, true)?;
        register_functions(&connection)?;
        #[cfg(feature = "statement-trace")]
        let mut connection = connection;
        #[cfg(feature = "statement-trace")]
        crate::statement_trace::install(&mut connection)?;
        Ok(connection)
    }

    fn take_reader(&self, path: &Path) -> anyhow::Result<Connection> {
        let pooled = self
            .readers
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .pop();
        match pooled {
            Some(connection) => Ok(connection),
            None => self.open_reader(path),
        }
    }

    fn return_reader(&self, connection: Connection) {
        let mut pool = self
            .readers
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if pool.len() < READER_POOL_MAX {
            pool.push(connection);
        }
    }

    fn clear_readers(&self) {
        self.readers
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clear();
    }

    /// Runs a read on a pooled read-only connection (or the shared connection in memory).
    pub fn read<T>(
        &self,
        work: impl FnOnce(&Connection) -> anyhow::Result<T>,
    ) -> anyhow::Result<T> {
        self.reads.fetch_add(1, Ordering::Relaxed);
        let Some(path) = self.path.as_deref() else {
            return work(&self.lock());
        };
        let connection = self.take_reader(path)?;
        let outcome = work(&connection);
        self.return_reader(connection);
        outcome
    }

    /// Runs a read on the writer connection, seeing its `TEMP` tables and `total_changes`.
    pub fn read_writer<T>(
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

/// Checkpoints every database this process still holds open (the shared handles and the ones
/// bound to a vault); the first failure is returned after all were tried.
pub fn checkpoint_open_databases() -> anyhow::Result<()> {
    checkpoint_handles(None)
}

/// [`checkpoint_open_databases`] for a command line tool: only the handles that wrote, and each
/// waits at most `wait` for another process to let go of the log.
pub fn checkpoint_written_databases(wait: Duration) -> anyhow::Result<()> {
    checkpoint_handles(Some(wait))
}

fn checkpoint_handles(only_written_within: Option<Duration>) -> anyhow::Result<()> {
    let mut handles: Vec<Arc<StateDb>> = REGISTRY
        .get()
        .map(|registry| {
            registry
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .values()
                .filter_map(Weak::upgrade)
                .collect()
        })
        .unwrap_or_default();
    handles.extend(crate::vault_binding::bound_databases());
    let mut first_error = None;
    for handle in handles {
        let outcome = match only_written_within {
            Some(wait) if handle.has_written() => handle.checkpoint_within(wait),
            Some(_) => Ok(()),
            None => handle.checkpoint(),
        };
        if let Err(error) = outcome {
            first_error.get_or_insert(error);
        }
    }
    first_error.map_or(Ok(()), Err)
}

/// A handle that wrote folds the log into the file when it is dropped, even while another
/// connection (another process, or a test that kept one) keeps the database open: SQLite only
/// removes the log when the last connection closes.
impl Drop for StateDb {
    fn drop(&mut self) {
        self.readers
            .get_mut()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clear();
        if self.path.is_none() || !self.has_written() {
            return;
        }
        let connection = self
            .connection
            .get_mut()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let _ = connection.execute_batch(PRAGMA_OPTIMIZE);
        if connection
            .busy_timeout(Duration::from_millis(DROP_CHECKPOINT_WAIT_MS))
            .is_ok()
        {
            let _ = connection.query_row(WAL_CHECKPOINT_TRUNCATE, [], |row| row.get::<_, i64>(0));
        }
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
