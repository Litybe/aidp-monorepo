use super::*;
use crate::embedder::Embedder;
use crate::indexer::Indexer;
use crate::models::constants::schema::GLOBAL_PROJECT;
use crate::models::index_options::IndexOptions;
use crate::test_support::{fixture_project, HashEmbedder, FAKE_MODEL, PROJECT};
use crate::vectors::cosine_blob;
use std::sync::Arc;

const QUERIES: [&str; 4] = ["saut heroine", "dash esquive", "forest boss", "jump damage"];
const LIMIT: usize = 7;
const OTHER_MODEL: &str = "other-model";
const MISSING_PROJECT: &str = "missing";
const DELETE_ALL_CHUNKS: &str = "DELETE FROM chunks";

fn indexed_file_store(dir: &tempfile::TempDir, model: &str) -> MemoryStore {
    let root = dir.path().join("project");
    let project = fixture_project(&root);
    let store = MemoryStore::open(&dir.path().join("memory.db")).unwrap();
    let embedder = HashEmbedder::new(model);
    Indexer::new(&store)
        .with_embedder(&embedder)
        .index(&project, &IndexOptions::default())
        .unwrap();
    store
}

fn sql_search(
    store: &MemoryStore,
    query_vector: &[f32],
    sources: &[Source],
    limit: usize,
) -> Vec<(f64, i64)> {
    let filter = if sources.is_empty() {
        String::new()
    } else {
        let list: Vec<String> = sources
            .iter()
            .map(|source| format!("'{}'", source.as_str()))
            .collect();
        format!("AND c.source IN ({}) ", list.join(", "))
    };
    let sql = format!(
        "SELECT c.rowid FROM chunks c WHERE {scope} {filter}",
        scope = project_scope("?1")
    );
    store
        .read(|connection| {
            let ids: Vec<i64> = connection
                .prepare(&sql)?
                .query_map([PROJECT], |row| row.get(0))?
                .collect::<std::result::Result<_, _>>()?;
            let mut scored = Vec::new();
            for id in ids {
                let blob: Option<Vec<u8>> = connection
                    .query_row(
                        "SELECT vector FROM chunk_vectors WHERE chunk_id = ?1 AND model = ?2",
                        rusqlite::params![id, FAKE_MODEL],
                        |row| row.get(0),
                    )
                    .ok();
                let Some(blob) = blob else { continue };
                let similarity = cosine_blob(query_vector, norm(query_vector), &blob);
                if similarity >= MIN_COSINE {
                    scored.push((similarity, id));
                }
            }
            sort_best_first(&mut scored);
            scored.truncate(limit);
            Ok(scored)
        })
        .unwrap()
}

fn query_vector(text: &str) -> Vec<f32> {
    HashEmbedder::new(FAKE_MODEL)
        .embed(&[text])
        .unwrap()
        .remove(0)
}

#[test]
fn cached_search_equals_the_sql_search() {
    let dir = tempfile::tempdir().unwrap();
    let store = indexed_file_store(&dir, FAKE_MODEL);
    let matrix = matrix_for(&store, PROJECT, FAKE_MODEL, HashEmbedder::new("m").dim()).unwrap();
    assert!(!matrix.is_empty());
    for text in QUERIES {
        let vector = query_vector(text);
        for sources in [vec![], vec![Source::Doc], vec![Source::Code, Source::Bible]] {
            let expected = sql_search(&store, &vector, &sources, LIMIT);
            assert_eq!(matrix.top(&vector, &sources, LIMIT), expected, "{text}");
        }
    }
}

#[test]
fn cache_is_reused_until_a_write_changes_the_vectors() {
    let dir = tempfile::tempdir().unwrap();
    let store = indexed_file_store(&dir, FAKE_MODEL);
    let dim = HashEmbedder::new("m").dim();
    let first = matrix_for(&store, PROJECT, FAKE_MODEL, dim).unwrap();
    let again = matrix_for(&store, PROJECT, FAKE_MODEL, dim).unwrap();
    assert!(Arc::ptr_eq(&first, &again));
    store
        .write(|transaction| {
            transaction.execute(DELETE_ALL_CHUNKS, [])?;
            Ok(())
        })
        .unwrap();
    let reloaded = matrix_for(&store, PROJECT, FAKE_MODEL, dim).unwrap();
    assert!(!Arc::ptr_eq(&first, &reloaded));
    assert!(!first.is_empty());
    assert!(reloaded.is_empty());
}

#[test]
fn a_write_by_another_connection_invalidates_the_cache() {
    let dir = tempfile::tempdir().unwrap();
    let store = indexed_file_store(&dir, FAKE_MODEL);
    let dim = HashEmbedder::new("m").dim();
    let before = matrix_for(&store, PROJECT, FAKE_MODEL, dim).unwrap();
    let other = MemoryStore::open(&dir.path().join("memory.db")).unwrap();
    other
        .write(|transaction| {
            transaction.execute(
                "UPDATE chunk_vectors SET model = ?1",
                rusqlite::params![OTHER_MODEL],
            )?;
            Ok(())
        })
        .unwrap();
    let after = matrix_for(&store, PROJECT, FAKE_MODEL, dim).unwrap();
    assert!(!before.is_empty());
    assert!(after.is_empty());
}

#[test]
fn cache_is_scoped_by_project_and_model() {
    let dir = tempfile::tempdir().unwrap();
    let store = indexed_file_store(&dir, FAKE_MODEL);
    let dim = HashEmbedder::new("m").dim();
    let own = matrix_for(&store, PROJECT, FAKE_MODEL, dim).unwrap();
    let other_project = matrix_for(&store, MISSING_PROJECT, FAKE_MODEL, dim).unwrap();
    let other_model = matrix_for(&store, PROJECT, OTHER_MODEL, dim).unwrap();
    assert!(!own.is_empty());
    assert!(other_project.is_empty());
    assert!(other_model.is_empty());
    assert_eq!(
        matrix_for(&store, GLOBAL_PROJECT, FAKE_MODEL, dim)
            .unwrap()
            .len(),
        0
    );
}
