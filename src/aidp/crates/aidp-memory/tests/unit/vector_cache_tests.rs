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
    let cache = VectorCache::new(CacheBounds::default());
    let dir = tempfile::tempdir().unwrap();
    let store = indexed_file_store(&dir, FAKE_MODEL);
    let matrix = cache
        .matrix(&store, PROJECT, FAKE_MODEL, HashEmbedder::new("m").dim())
        .unwrap();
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
    let cache = VectorCache::new(CacheBounds::default());
    let dir = tempfile::tempdir().unwrap();
    let store = indexed_file_store(&dir, FAKE_MODEL);
    let dim = HashEmbedder::new("m").dim();
    let first = cache.matrix(&store, PROJECT, FAKE_MODEL, dim).unwrap();
    let again = cache.matrix(&store, PROJECT, FAKE_MODEL, dim).unwrap();
    assert!(Arc::ptr_eq(&first, &again));
    store
        .write(|transaction| {
            transaction.execute(DELETE_ALL_CHUNKS, [])?;
            Ok(())
        })
        .unwrap();
    let reloaded = cache.matrix(&store, PROJECT, FAKE_MODEL, dim).unwrap();
    assert!(!Arc::ptr_eq(&first, &reloaded));
    assert!(!first.is_empty());
    assert!(reloaded.is_empty());
}

#[test]
fn a_write_by_another_connection_invalidates_the_cache() {
    let cache = VectorCache::new(CacheBounds::default());
    let dir = tempfile::tempdir().unwrap();
    let store = indexed_file_store(&dir, FAKE_MODEL);
    let dim = HashEmbedder::new("m").dim();
    let before = cache.matrix(&store, PROJECT, FAKE_MODEL, dim).unwrap();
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
    let after = cache.matrix(&store, PROJECT, FAKE_MODEL, dim).unwrap();
    assert!(!before.is_empty());
    assert!(after.is_empty());
}

#[test]
fn cache_is_scoped_by_project_and_model() {
    let cache = VectorCache::new(CacheBounds::default());
    let dir = tempfile::tempdir().unwrap();
    let store = indexed_file_store(&dir, FAKE_MODEL);
    let dim = HashEmbedder::new("m").dim();
    let own = cache.matrix(&store, PROJECT, FAKE_MODEL, dim).unwrap();
    let other_project = cache
        .matrix(&store, MISSING_PROJECT, FAKE_MODEL, dim)
        .unwrap();
    let other_model = cache.matrix(&store, PROJECT, OTHER_MODEL, dim).unwrap();
    assert!(!own.is_empty());
    assert!(other_project.is_empty());
    assert!(other_model.is_empty());
    assert_eq!(
        cache
            .matrix(&store, GLOBAL_PROJECT, FAKE_MODEL, dim)
            .unwrap()
            .len(),
        0
    );
}

const EXTRA_PROJECTS: [&str; 3] = ["extra-a", "extra-b", "extra-c"];

fn bounds(max_matrices: usize, max_bytes: usize) -> CacheBounds {
    CacheBounds {
        idle_ttl: std::time::Duration::from_secs(60),
        max_matrices,
        max_bytes,
    }
}

#[test]
fn an_idle_matrix_is_dropped_and_reloaded_on_the_next_use() {
    let dir = tempfile::tempdir().unwrap();
    let store = indexed_file_store(&dir, FAKE_MODEL);
    let dim = HashEmbedder::new("m").dim();
    let cache = VectorCache::new(bounds(4, usize::MAX));
    let first = cache.matrix(&store, PROJECT, FAKE_MODEL, dim).unwrap();
    let path = store.file_path().unwrap().to_path_buf();
    assert_eq!(cache.cached_for(&path), 1);

    let soon = Instant::now() + std::time::Duration::from_secs(30);
    assert_eq!(cache.evict_idle_at(soon), 0);
    assert_eq!(cache.cached_for(&path), 1);

    let later = Instant::now() + std::time::Duration::from_secs(120);
    assert_eq!(cache.evict_idle_at(later), 1);

    let kept = VectorCache::new(CacheBounds {
        idle_ttl: std::time::Duration::ZERO,
        max_matrices: 1,
        max_bytes: usize::MAX,
    });
    kept.matrix(&store, "p", "m", 2).unwrap();
    assert_eq!(kept.evict_idle_at(later), 0);
    assert!(cache.is_empty());
    let reloaded = cache.matrix(&store, PROJECT, FAKE_MODEL, dim).unwrap();
    assert!(!Arc::ptr_eq(&first, &reloaded));
    assert_eq!(reloaded.len(), first.len());
}

#[test]
fn the_least_recently_used_matrix_goes_when_the_count_cap_is_passed() {
    let dir = tempfile::tempdir().unwrap();
    let store = indexed_file_store(&dir, FAKE_MODEL);
    let dim = HashEmbedder::new("m").dim();
    let cache = VectorCache::new(bounds(2, usize::MAX));
    let own = cache.matrix(&store, PROJECT, FAKE_MODEL, dim).unwrap();
    for project in EXTRA_PROJECTS {
        cache.matrix(&store, project, FAKE_MODEL, dim).unwrap();
        assert!(cache.len() <= 2);
    }
    assert_eq!(cache.len(), 2);
    let again = cache.matrix(&store, PROJECT, FAKE_MODEL, dim).unwrap();
    assert!(!Arc::ptr_eq(&own, &again), "the oldest matrix was evicted");
}

#[test]
fn the_byte_cap_keeps_the_matrix_just_used_even_when_it_alone_is_over() {
    let dir = tempfile::tempdir().unwrap();
    let store = indexed_file_store(&dir, FAKE_MODEL);
    let dim = HashEmbedder::new("m").dim();
    let cache = VectorCache::new(bounds(8, 1));
    let own = cache.matrix(&store, PROJECT, FAKE_MODEL, dim).unwrap();
    assert!(own.bytes() > 1);
    assert_eq!(cache.len(), 1);
    cache
        .matrix(&store, EXTRA_PROJECTS[0], FAKE_MODEL, dim)
        .unwrap();
    assert_eq!(cache.len(), 1);
}

#[test]
fn a_vector_costs_four_bytes_a_component_plus_seventeen_bytes_of_bookkeeping() {
    let dir = tempfile::tempdir().unwrap();
    let store = indexed_file_store(&dir, FAKE_MODEL);
    let dim = HashEmbedder::new("m").dim();
    let matrix = VectorCache::new(bounds(4, usize::MAX))
        .matrix(&store, PROJECT, FAKE_MODEL, dim)
        .unwrap();
    let per_vector =
        dim * BYTES_PER_COMPONENT + size_of::<i64>() + size_of::<f64>() + size_of::<Source>();
    assert_eq!(matrix.bytes(), matrix.len() * per_vector);
}

#[test]
fn vectors_of_another_size_are_counted_not_silently_lost() {
    let dir = tempfile::tempdir().unwrap();
    let store = indexed_file_store(&dir, FAKE_MODEL);
    let dim = HashEmbedder::new("m").dim();
    let cache = VectorCache::new(bounds(4, usize::MAX));
    let kept = cache.matrix(&store, PROJECT, FAKE_MODEL, dim).unwrap();
    assert!(!kept.is_empty());
    assert_eq!(kept.skipped(), 0);
    let other = cache.matrix(&store, PROJECT, FAKE_MODEL, dim + 1).unwrap();
    assert_eq!((other.len(), other.skipped()), (0, kept.len()));
}
