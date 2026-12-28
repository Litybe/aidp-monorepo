//! The SQLite database: one writer connection, WAL, versioned migrations.

use crate::error::{MemoryError, Result};
use crate::models::constants::code_graph::GRAPH_FILES_SOURCE;
use crate::models::constants::limits::{PRUNE_BATCH, RETIRED_RUN_SOURCE};
use crate::models::constants::paths::{DB_FILE, MEMORY_DIR};
use crate::models::constants::schema::MIGRATIONS;
use crate::models::constants::sessions::JOURNAL_DIR;
use crate::models::enums::Source;
use crate::models::prune_report::PruneReport;
use crate::models::purge_report::PurgeReport;
use crate::models::store_stats::StoreStats;
use rusqlite::{params, Connection, OpenFlags, Transaction, TransactionBehavior};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

const USER_VERSION: &str = "user_version";
const VACUUM: &str = "VACUUM";
/// Merges the FTS segments, dropping the tombstones the deletions left (most of the index after a prune).
const OPTIMIZE_CHUNKS_FTS: &str = "INSERT INTO chunks_fts(chunks_fts) VALUES('optimize')";
const WAL_CHECKPOINT_TRUNCATE: &str = "PRAGMA wal_checkpoint(TRUNCATE)";
const READER_UNAVAILABLE: &str = "the shared read connection vanished";

/// Path of the database under a gateway state directory.
pub fn db_path(gateway_dir: &Path) -> PathBuf {
    gateway_dir.join(MEMORY_DIR).join(DB_FILE)
}

/// Handle on the memory database; every call goes through its single connection.
pub struct MemoryStore {
    connection: Mutex<Connection>,
    path: Option<PathBuf>,
    reader: Mutex<Option<Connection>>,
    reader_opens: AtomicUsize,
}

impl MemoryStore {
    /// Opens `<gateway_dir>/memory/memory.db`, creating it and migrating it.
    pub fn open_in(gateway_dir: &Path) -> Result<Self> {
        Self::open(&db_path(gateway_dir))
    }

    /// Opens the database file at `path`, creating its folder.
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let connection = Connection::open(path)?;
        Self::prepare(connection, Some(path.to_path_buf()))
    }

    /// An in-memory database, for tests.
    pub fn open_in_memory() -> Result<Self> {
        Self::prepare(Connection::open_in_memory()?, None)
    }

    fn prepare(connection: Connection, path: Option<PathBuf>) -> Result<Self> {
        connection.busy_timeout(aidp_core::settings::current().memory.busy_timeout())?;
        Self::enable_wal(&connection)?;
        connection.pragma_update(None, "synchronous", "NORMAL")?;
        connection.pragma_update(None, "foreign_keys", true)?;
        let store = Self {
            connection: Mutex::new(connection),
            path,
            reader: Mutex::new(None),
            reader_opens: AtomicUsize::new(0),
        };
        store.migrate()?;
        Ok(store)
    }

    /// Switches to WAL; SQLite reports `SQLITE_BUSY` without waiting when two connections convert
    /// a brand-new file at once, so the switch is retried for as long as the busy timeout.
    fn enable_wal(connection: &Connection) -> Result<()> {
        let deadline =
            std::time::Instant::now() + aidp_core::settings::current().memory.busy_timeout();
        loop {
            match connection.pragma_update(None, "journal_mode", "WAL") {
                Err(rusqlite::Error::SqliteFailure(error, _))
                    if error.code == rusqlite::ErrorCode::DatabaseBusy
                        && std::time::Instant::now() < deadline =>
                {
                    std::thread::sleep(Duration::from_millis(10));
                }
                other => return Ok(other?),
            }
        }
    }

    fn migrate(&self) -> Result<()> {
        let mut connection = self.lock();
        let current: usize = connection.pragma_query_value(None, USER_VERSION, |row| row.get(0))?;
        for (index, script) in MIGRATIONS.iter().enumerate().skip(current) {
            let transaction =
                connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let applied: usize =
                transaction.pragma_query_value(None, USER_VERSION, |row| row.get(0))?;
            if applied > index {
                continue;
            }
            transaction.execute_batch(script)?;
            transaction.pragma_update(None, USER_VERSION, index + 1)?;
            transaction.commit()?;
        }
        Ok(())
    }

    /// Schema version stored in the database.
    pub fn schema_version(&self) -> Result<usize> {
        Ok(self
            .lock()
            .pragma_query_value(None, USER_VERSION, |row| row.get(0))?)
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

    /// Runs a read; a file database is read through one read-only connection (WAL, so reads never
    /// wait on writers) kept for the next read. A read that starts while another holds it opens a
    /// temporary connection instead.
    pub fn read<T>(&self, work: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
        let Some(path) = &self.path else {
            return work(&self.lock());
        };
        let Ok(mut shared) = self.reader.try_lock() else {
            return work(&Self::open_reader(path)?);
        };
        if shared.is_none() {
            *shared = Some(Self::open_reader(path)?);
            self.reader_opens.fetch_add(1, Ordering::Relaxed);
        }
        let result = match shared.as_ref() {
            Some(connection) => work(connection),
            None => return Err(MemoryError::Conflict(READER_UNAVAILABLE.to_string())),
        };
        if result.is_err() {
            *shared = None;
        }
        result
    }

    /// Folds the `-wal` file into the database and truncates it: the shared read connection is
    /// closed first so it cannot hold the log. A no-op for an in-memory database.
    pub fn checkpoint(&self) -> Result<()> {
        if self.path.is_none() {
            return Ok(());
        }
        if let Ok(mut shared) = self.reader.try_lock() {
            *shared = None;
        }
        self.lock()
            .query_row(WAL_CHECKPOINT_TRUNCATE, [], |row| row.get::<_, i64>(0))?;
        Ok(())
    }

    /// How many times the shared read connection was opened.
    pub fn reader_opens(&self) -> usize {
        self.reader_opens.load(Ordering::Relaxed)
    }

    fn open_reader(path: &Path) -> Result<Connection> {
        let connection = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        connection.busy_timeout(aidp_core::settings::current().memory.busy_timeout())?;
        Ok(connection)
    }

    /// Runs a write inside one transaction, committed when `work` succeeds.
    pub fn write<T>(&self, work: impl FnOnce(&Transaction) -> Result<T>) -> Result<T> {
        let mut connection = self.lock();
        let transaction = connection.transaction()?;
        let value = work(&transaction)?;
        transaction.commit()?;
        Ok(value)
    }

    /// Deletes the index of a key that holds no memory, then compacts the database.
    pub fn purge_index(&self, project: &str) -> Result<PurgeReport> {
        let (chunks, files, graph_rows) = self.write(|transaction| {
            let memories: i64 = transaction.query_row(
                "SELECT COUNT(*) FROM memories WHERE project = ?1",
                params![project],
                |row| row.get(0),
            )?;
            if memories > 0 {
                return Err(MemoryError::Conflict(format!(
                    "`{project}` holds {memories} memories; its index is not purged"
                )));
            }
            let mut graph_rows = transaction.execute(
                "DELETE FROM files WHERE project = ?1 AND source = ?2",
                params![project, GRAPH_FILES_SOURCE],
            )?;
            graph_rows += transaction.execute(
                "DELETE FROM code_nodes WHERE project = ?1",
                params![project],
            )?;
            graph_rows += transaction.execute(
                "DELETE FROM code_edges WHERE project = ?1",
                params![project],
            )?;
            let chunks =
                transaction.execute("DELETE FROM chunks WHERE project = ?1", params![project])?;
            let files =
                transaction.execute("DELETE FROM files WHERE project = ?1", params![project])?;
            Ok((chunks, files, graph_rows))
        })?;
        if chunks + files + graph_rows == 0 {
            return Err(MemoryError::NotFound(format!(
                "no index for the key `{project}`"
            )));
        }
        let compacted = self.lock().execute_batch(VACUUM).is_ok();
        Ok(PurgeReport {
            chunks,
            files,
            compacted,
        })
    }

    /// Deletes the chunks and files of the retired `run` source and of the session journals, a
    /// batch per transaction so the writer lock is never held long, then folds the log; `vacuum`
    /// also compacts the file (the daemon stopped, about twice the file size free on disk).
    pub fn prune(&self, vacuum: bool) -> Result<PruneReport> {
        let bytes_before = self.db_bytes();
        let stale = format!(
            "source = '{RETIRED_RUN_SOURCE}' OR (source = '{knowledge}' AND '/' || path LIKE '%/!{JOURNAL_DIR}/%' ESCAPE '!')",
            knowledge = Source::Knowledge.as_str()
        );
        let chunks = self.delete_stale("chunks", "rowid", &stale)?;
        let files = self.delete_stale("files", "rowid", &stale)?;
        self.write(|transaction| Ok(transaction.execute_batch(OPTIMIZE_CHUNKS_FTS)?))?;
        self.checkpoint()?;
        if vacuum {
            self.lock().execute_batch(VACUUM)?;
        }
        Ok(PruneReport {
            chunks,
            files,
            bytes_before,
            bytes_after: self.db_bytes(),
            vacuumed: vacuum,
        })
    }

    fn delete_stale(&self, table: &str, key: &str, stale: &str) -> Result<usize> {
        let sql = format!(
            "DELETE FROM {table} WHERE {key} IN (SELECT {key} FROM {table} WHERE {stale} LIMIT {PRUNE_BATCH})"
        );
        let mut total = 0;
        loop {
            let deleted = self.write(|transaction| Ok(transaction.execute(&sql, [])?))?;
            if deleted == 0 {
                return Ok(total);
            }
            total += deleted;
            tracing::info!(table, deleted = total, "pruned");
        }
    }

    fn db_bytes(&self) -> u64 {
        self.path
            .as_ref()
            .and_then(|path| std::fs::metadata(path).ok())
            .map_or(0, |metadata| metadata.len())
    }

    /// Counts and file size for one project.
    pub fn stats(&self, project: &str) -> Result<StoreStats> {
        let (chunks, files, memories) = self.read(|connection| {
            let count = |table: &str| -> Result<usize> {
                Ok(connection.query_row(
                    &format!("SELECT COUNT(*) FROM {table} WHERE project = ?1"),
                    params![project],
                    |row| row.get(0),
                )?)
            };
            let files: usize = connection.query_row(
                "SELECT COUNT(*) FROM files WHERE project = ?1 AND source != ?2",
                params![project, GRAPH_FILES_SOURCE],
                |row| row.get(0),
            )?;
            Ok((count("chunks")?, files, count("memories")?))
        })?;
        Ok(StoreStats {
            chunks,
            files,
            memories,
            db_bytes: self.db_bytes(),
        })
    }
}

impl From<std::num::ParseIntError> for MemoryError {
    fn from(error: std::num::ParseIntError) -> Self {
        MemoryError::Invalid(error.to_string())
    }
}

#[cfg(test)]
#[path = "../tests/unit/store_tests.rs"]
mod tests;
