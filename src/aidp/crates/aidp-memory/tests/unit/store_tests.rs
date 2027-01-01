use super::*;

#[test]
fn migrations_run_once_and_set_version() {
    let dir = tempfile::tempdir().unwrap();
    let store = MemoryStore::open_in(dir.path()).unwrap();
    assert_eq!(store.schema_version().unwrap(), MIGRATIONS.len());
    drop(store);
    let again = MemoryStore::open_in(dir.path()).unwrap();
    assert_eq!(again.schema_version().unwrap(), MIGRATIONS.len());
    assert!(db_path(dir.path()).is_file());
}

#[test]
fn database_uses_wal() {
    let dir = tempfile::tempdir().unwrap();
    let store = MemoryStore::open_in(dir.path()).unwrap();
    let mode: String = store
        .read(|c| Ok(c.pragma_query_value(None, "journal_mode", |r| r.get(0))?))
        .unwrap();
    assert_eq!(mode, "wal");
}

#[test]
fn a_database_from_a_newer_binary_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    drop(MemoryStore::open_in(dir.path()).unwrap());
    Connection::open(db_path(dir.path()))
        .unwrap()
        .pragma_update(None, "user_version", 999)
        .unwrap();
    let error = MemoryStore::open_in(dir.path()).map(|_| ()).unwrap_err();
    assert!(matches!(error, crate::error::MemoryError::Conflict(_)));
    assert!(error.to_string().contains("upgrade aidp"));
}

const PURGED_KEY: &str = ".worktree";
const KEPT_KEY: &str = "pixelhood";

fn add_indexed_file(store: &MemoryStore, project: &str) {
    store
        .write(|tx| {
            tx.execute(
                "INSERT INTO chunks (id, project, source, path, line_start, line_end, title, text, hash, mtime) \
                 VALUES (?1, ?2, 'doc', 'a.md', 1, 1, 'Foret', 'La foret enchantee', 'h', 0)",
                params![format!("chunk-{project}"), project],
            )?;
            tx.execute(
                "INSERT INTO files (project, source, path, size, mtime, hash) VALUES (?1, 'doc', 'a.md', 1, 0, 'h')",
                params![project],
            )?;
            Ok(())
        })
        .unwrap();
}

fn fts_hits(store: &MemoryStore) -> i64 {
    store
        .read(|c| {
            Ok(c.query_row(
                "SELECT COUNT(*) FROM chunks_fts WHERE chunks_fts MATCH 'foret'",
                [],
                |r| r.get(0),
            )?)
        })
        .unwrap()
}

#[test]
fn purge_removes_one_key_and_leaves_the_others() {
    let dir = tempfile::tempdir().unwrap();
    let store = MemoryStore::open_in(dir.path()).unwrap();
    add_indexed_file(&store, PURGED_KEY);
    add_indexed_file(&store, KEPT_KEY);
    let report = store.purge_index(PURGED_KEY).unwrap();
    assert_eq!(
        report,
        PurgeReport {
            chunks: 1,
            files: 1,
            compacted: true
        }
    );
    assert_eq!(store.stats(KEPT_KEY).unwrap().chunks, 1);
    assert_eq!(store.stats(PURGED_KEY).unwrap().chunks, 0);
    assert_eq!(fts_hits(&store), 1);
}

#[test]
fn purge_of_an_unknown_key_is_not_found() {
    let store = MemoryStore::open_in_memory().unwrap();
    let error = store.purge_index(PURGED_KEY).unwrap_err();
    assert!(matches!(error, MemoryError::NotFound(_)));
}

#[test]
fn purge_refuses_a_key_holding_memories() {
    let store = MemoryStore::open_in_memory().unwrap();
    add_indexed_file(&store, KEPT_KEY);
    crate::manager::MemoryManager::new(&store)
        .add(crate::models::new_memory::NewMemory::proposal(
            KEPT_KEY.to_string(),
            crate::models::enums::memory_kind::MemoryKind::Fact,
            "Titre".to_string(),
            "Texte".to_string(),
        ))
        .unwrap();
    let error = store.purge_index(KEPT_KEY).unwrap_err();
    assert!(matches!(error, MemoryError::Conflict(_)));
    assert_eq!(fts_hits(&store), 1);
}

#[test]
fn fts_handles_french_accents() {
    let store = MemoryStore::open_in_memory().unwrap();
    store
        .write(|tx| {
            tx.execute(
                "INSERT INTO chunks (id, project, source, path, line_start, line_end, title, text, hash, mtime) \
                 VALUES ('i', 'p', 'doc', 'a.md', 1, 1, 'Forêt', 'La héroïne traverse la forêt enchantée', 'h', 0)",
                [],
            )?;
            Ok(())
        })
        .unwrap();
    let hits: i64 = store
        .read(|c| {
            Ok(c.query_row(
                "SELECT COUNT(*) FROM chunks_fts WHERE chunks_fts MATCH 'heroine AND foret'",
                [],
                |r| r.get(0),
            )?)
        })
        .unwrap();
    assert_eq!(hits, 1);
}

#[test]
fn chunk_vectors_follow_their_chunk_on_delete() {
    let store = MemoryStore::open_in_memory().unwrap();
    store
        .write(|tx| {
            tx.execute(
                "INSERT INTO chunks (id, project, source, path, line_start, line_end, title, text, hash, mtime) \
                 VALUES ('p:doc:a#0', 'p', 'doc', 'a.md', 1, 1, 't', 'x', 'h', 0)",
                [],
            )?;
            let rowid: i64 = tx.query_row("SELECT rowid FROM chunks", [], |row| row.get(0))?;
            tx.execute(
                "INSERT INTO chunk_vectors (chunk_id, model, dim, vector) VALUES (?1, 'm', 1, x'00000000')",
                [rowid],
            )?;
            tx.execute("DELETE FROM chunks", [])?;
            Ok(())
        })
        .unwrap();
    let left: i64 = store
        .read(|c| Ok(c.query_row("SELECT COUNT(*) FROM chunk_vectors", [], |row| row.get(0))?))
        .unwrap();
    assert_eq!(left, 0);
}

#[test]
fn reads_share_one_connection_and_a_nested_read_opens_a_temporary_one() {
    let dir = tempfile::tempdir().unwrap();
    let store = MemoryStore::open(&dir.path().join("memory.db")).unwrap();
    for _ in 0..5 {
        let version: i64 = store
            .read(|connection| Ok(connection.query_row("SELECT 1", [], |row| row.get(0))?))
            .unwrap();
        assert_eq!(version, 1);
    }
    assert_eq!(store.reader_opens(), 1);
    let nested = store
        .read(|_| {
            store.read(|connection| {
                Ok(connection.query_row("SELECT 2", [], |row| row.get::<_, i64>(0))?)
            })
        })
        .unwrap();
    assert_eq!(nested, 2);
    assert_eq!(store.reader_opens(), 1);
}

#[test]
fn a_failed_read_drops_the_shared_connection_and_the_next_one_reopens_it() {
    let dir = tempfile::tempdir().unwrap();
    let store = MemoryStore::open(&dir.path().join("memory.db")).unwrap();
    let failed: Result<i64> = store.read(|connection| {
        Ok(connection.query_row("SELECT * FROM no_such_table", [], |row| row.get(0))?)
    });
    assert!(failed.is_err());
    store
        .read(|connection| Ok(connection.query_row("SELECT 1", [], |row| row.get::<_, i64>(0))?))
        .unwrap();
    assert_eq!(store.reader_opens(), 2);
}

fn add_pruned_chunk(store: &MemoryStore, id: &str, source: &str, path: &str, text: &str) {
    store
        .write(|tx| {
            tx.execute(
                "INSERT INTO chunks (id, project, source, path, line_start, line_end, title, text, hash, mtime) \
                 VALUES (?1, 'p', ?2, ?3, 1, 1, 't', ?4, 'h', 0)",
                params![id, source, path, text],
            )?;
            let rowid = tx.last_insert_rowid();
            tx.execute(
                "INSERT INTO chunk_vectors (chunk_id, model, dim, vector) VALUES (?1, 'm', 1, x'00')",
                params![rowid],
            )?;
            tx.execute(
                "INSERT INTO files (project, source, path, size, mtime, hash) VALUES ('p', ?1, ?2, 1, 0, 'h')",
                params![source, path],
            )?;
            Ok(())
        })
        .unwrap();
}

fn count(store: &MemoryStore, sql: &str) -> i64 {
    store
        .read(|c| Ok(c.query_row(sql, [], |row| row.get(0))?))
        .unwrap()
}

#[test]
fn prune_keeps_only_knowledge_outside_journals() {
    let dir = tempfile::tempdir().unwrap();
    let store = MemoryStore::open_in(dir.path()).unwrap();
    add_pruned_chunk(&store, "r", "run", "Pipelines/x/a.json", "zorglub");
    add_pruned_chunk(
        &store,
        "j",
        "knowledge",
        "Knowledge/x/_journal/a.md",
        "zorglub",
    );
    add_pruned_chunk(&store, "k", "knowledge", "Knowledge/x/note.md", "gardee");
    let generation = count(&store, "SELECT value FROM vector_generation");
    let report = store.prune(true).unwrap();
    assert_eq!((report.chunks, report.files), (2, 2));
    assert!(report.vacuumed);
    assert_eq!(count(&store, "SELECT COUNT(*) FROM chunks"), 1);
    assert_eq!(count(&store, "SELECT COUNT(*) FROM files"), 1);
    assert_eq!(count(&store, "SELECT COUNT(*) FROM chunk_vectors"), 1);
    assert_eq!(
        count(
            &store,
            "SELECT COUNT(*) FROM chunk_vectors WHERE chunk_id NOT IN (SELECT rowid FROM chunks)"
        ),
        0
    );
    assert_eq!(
        count(
            &store,
            "SELECT COUNT(*) FROM chunks_fts WHERE chunks_fts MATCH 'zorglub'"
        ),
        0
    );
    assert!(count(&store, "SELECT value FROM vector_generation") > generation);
}
