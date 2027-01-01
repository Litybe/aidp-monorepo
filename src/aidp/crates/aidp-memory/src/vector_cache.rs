//! Chunk vectors of one project and model as a contiguous matrix, cached per database file.

use crate::error::Result;
use crate::models::constants::embedding::{BYTES_PER_COMPONENT, MIN_COSINE, SCAN_PRUNE_FACTOR};
use crate::models::constants::vector_cache::SWEEP_INTERVAL;
use crate::models::enums::source::Source;
use crate::retriever::project_scope;
use crate::store::MemoryStore;
use crate::vectors::{cosine_row, extend_vector, norm};
use aidp_util::sync::lock;
use rusqlite::Connection;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard};
use std::time::{Duration, Instant};

type CacheKey = (PathBuf, String, String, usize);

/// One cached matrix, its recency and its size, readable without locking the matrix itself.
#[derive(Default)]
struct Slot {
    matrix: Mutex<Option<(i64, Arc<VectorMatrix>)>>,
    last_used_ms: AtomicU64,
    last_used_sequence: AtomicU64,
    bytes: AtomicUsize,
}

/// How many matrices, how many bytes and how long a [`VectorCache`] may hold them.
#[derive(Debug, Clone, Copy)]
pub struct CacheBounds {
    pub idle_ttl: Duration,
    pub max_matrices: usize,
    pub max_bytes: usize,
}

impl Default for CacheBounds {
    fn default() -> Self {
        let memory = &aidp_core::settings::current().memory;
        Self {
            idle_ttl: memory.vector_cache_idle(),
            max_matrices: memory.vector_cache_max_matrices(),
            max_bytes: memory.vector_cache_max_bytes(),
        }
    }
}

/// Matrices keyed by database file, project, model and dimension, evicted over a bound, or when idle if a limit is set.
pub struct VectorCache {
    slots: Mutex<HashMap<CacheKey, Arc<Slot>>>,
    bounds: Option<CacheBounds>,
    sweeper_running: AtomicBool,
    use_sequence: AtomicU64,
}

static GLOBAL: LazyLock<VectorCache> = LazyLock::new(VectorCache::live);
static ANCHOR: LazyLock<Instant> = LazyLock::new(Instant::now);

fn millis_at(instant: Instant) -> u64 {
    u64::try_from(instant.saturating_duration_since(*ANCHOR).as_millis()).unwrap_or(u64::MAX)
}

const GENERATION_SQL: &str = "SELECT value FROM vector_generation WHERE id = 1";

/// The vectors of one model that a project can search, row `i` being chunk `ids[i]`.
pub struct VectorMatrix {
    dim: usize,
    ids: Vec<i64>,
    sources: Vec<Source>,
    norms: Vec<f64>,
    values: Vec<f32>,
    skipped: usize,
}

impl VectorMatrix {
    /// Reads the vectors of `model` of the chunks in the scope of `project`.
    /// Only the scoped vectors are read, in rowid order, to spare a cold disk.
    pub fn load(connection: &Connection, project: &str, model: &str, dim: usize) -> Result<Self> {
        let sql = format!(
            "WITH scoped AS MATERIALIZED (SELECT c.rowid AS id, c.source AS source FROM chunks c              WHERE {scope} ORDER BY c.rowid)              SELECT v.chunk_id, s.source, v.vector FROM scoped s              CROSS JOIN chunk_vectors v ON v.chunk_id = s.id              WHERE v.model = ?2",
            scope = project_scope("?1")
        );
        let mut statement = connection.prepare(&sql)?;
        let mut rows = statement.query(rusqlite::params![project, model])?;
        let mut matrix = Self {
            dim,
            ids: Vec::new(),
            sources: Vec::new(),
            norms: Vec::new(),
            values: Vec::new(),
            skipped: 0,
        };
        while let Some(row) = rows.next()? {
            let blob = row.get_ref(2)?.as_blob().map_err(rusqlite::Error::from)?;
            if blob.len() != dim * BYTES_PER_COMPONENT {
                matrix.skipped += 1;
                continue;
            }
            let Ok(source) = Source::parse(&row.get::<_, String>(1)?) else {
                matrix.skipped += 1;
                continue;
            };
            let start = matrix.values.len();
            extend_vector(&mut matrix.values, blob);
            matrix.norms.push(norm(&matrix.values[start..]));
            matrix.ids.push(row.get(0)?);
            matrix.sources.push(source);
        }
        if matrix.skipped > 0 {
            tracing::warn!(
                project,
                model,
                dim,
                skipped = matrix.skipped,
                "vectors of another size or an unknown source left out of the search"
            );
        }
        Ok(matrix)
    }

    /// Number of vectors.
    pub fn len(&self) -> usize {
        self.ids.len()
    }

    /// Stored vectors left out for their size or their source.
    pub fn skipped(&self) -> usize {
        self.skipped
    }

    /// Whether the matrix holds no vector.
    pub fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }

    /// Bytes held by the matrix.
    pub fn bytes(&self) -> usize {
        self.values.len() * BYTES_PER_COMPONENT
            + self.ids.len() * (size_of::<i64>() + size_of::<f64>() + size_of::<Source>())
    }

    /// The `limit` best `(cosine, chunk rowid)` of at least `MIN_COSINE`, best first, ties by lowest rowid.
    /// An empty `sources` accepts every source.
    pub fn top(&self, query: &[f32], sources: &[Source], limit: usize) -> Vec<(f64, i64)> {
        if query.len() != self.dim || self.dim == 0 {
            return Vec::new();
        }
        let query_norm = norm(query);
        let mut scored: Vec<(f64, i64)> = Vec::new();
        for (index, row) in self.values.chunks_exact(self.dim).enumerate() {
            if !sources.is_empty() && !sources.contains(&self.sources[index]) {
                continue;
            }
            let similarity = cosine_row(query, query_norm, row, self.norms[index]);
            if similarity >= MIN_COSINE {
                scored.push((similarity, self.ids[index]));
                if scored.len() >= limit * SCAN_PRUNE_FACTOR {
                    sort_best_first(&mut scored);
                    scored.truncate(limit);
                }
            }
        }
        sort_best_first(&mut scored);
        scored.truncate(limit);
        scored
    }
}

fn sort_best_first(scored: &mut [(f64, i64)]) {
    scored.sort_by(|left, right| right.0.total_cmp(&left.0).then(left.1.cmp(&right.1)));
}

/// Counter the database bumps on every change of the vectors, whichever process writes.
pub fn vector_generation(connection: &Connection) -> Result<i64> {
    Ok(connection.query_row(GENERATION_SQL, [], |row| row.get(0))?)
}

/// The matrix of `project` and `model` from the process-wide cache; see [`VectorCache::matrix`].
pub fn matrix_for(
    store: &MemoryStore,
    project: &str,
    model: &str,
    dim: usize,
) -> Result<Arc<VectorMatrix>> {
    let matrix = GLOBAL.matrix(store, project, model, dim)?;
    if store.file_path().is_some() {
        GLOBAL.ensure_sweeper();
    }
    Ok(matrix)
}

impl VectorCache {
    /// An empty cache with the given bounds.
    pub fn new(bounds: CacheBounds) -> Self {
        Self {
            slots: Mutex::new(HashMap::new()),
            bounds: Some(bounds),
            sweeper_running: AtomicBool::new(false),
            use_sequence: AtomicU64::new(0),
        }
    }

    /// An empty cache whose bounds are read from the settings at each use.
    fn live() -> Self {
        Self {
            bounds: None,
            ..Self::new(CacheBounds::default())
        }
    }

    fn bounds(&self) -> CacheBounds {
        self.bounds.unwrap_or_default()
    }

    /// Marks `slot` as used now: wall time for the idle limit, a strictly increasing counter for LRU order.
    fn touch(&self, slot: &Slot) {
        slot.last_used_ms
            .store(millis_at(Instant::now()), Ordering::Relaxed);
        slot.last_used_sequence.store(
            self.use_sequence.fetch_add(1, Ordering::Relaxed),
            Ordering::Relaxed,
        );
    }

    fn slots(&self) -> MutexGuard<'_, HashMap<CacheKey, Arc<Slot>>> {
        lock(&self.slots)
    }

    /// The matrix of `project` and `model`, reloaded only when a write changed the vectors since it
    /// was built. A database without a file is read each time.
    pub fn matrix(
        &self,
        store: &MemoryStore,
        project: &str,
        model: &str,
        dim: usize,
    ) -> Result<Arc<VectorMatrix>> {
        let Some(path) = store.file_path() else {
            return store.read(|connection| {
                Ok(Arc::new(VectorMatrix::load(
                    connection, project, model, dim,
                )?))
            });
        };
        let key = (
            path.to_path_buf(),
            project.to_string(),
            model.to_string(),
            dim,
        );
        let slot = self.slots().entry(key).or_default().clone();
        self.touch(&slot);
        let mut guard = lock(&slot.matrix);
        let matrix = store.read(|connection| {
            let generation = vector_generation(connection)?;
            if let Some((cached, matrix)) = guard.as_ref() {
                if *cached == generation {
                    return Ok(matrix.clone());
                }
            }
            let started = Instant::now();
            let matrix = Arc::new(VectorMatrix::load(connection, project, model, dim)?);
            tracing::info!(
                project,
                model,
                vectors = matrix.len(),
                bytes = matrix.bytes(),
                elapsed_ms = started.elapsed().as_millis() as u64,
                "vector matrix loaded"
            );
            *guard = Some((generation, matrix.clone()));
            Ok(matrix)
        })?;
        drop(guard);
        slot.bytes.store(matrix.bytes(), Ordering::Relaxed);
        self.touch(&slot);
        self.enforce_bounds(&slot);
        Ok(matrix)
    }

    /// Drops the least recently used slots while the cache holds too many matrices or bytes;
    /// `keep` (the matrix just used) stays.
    fn enforce_bounds(&self, keep: &Arc<Slot>) {
        let bounds = self.bounds();
        let mut slots = self.slots();
        loop {
            let bytes: usize = slots
                .values()
                .map(|slot| slot.bytes.load(Ordering::Relaxed))
                .sum();
            if slots.len() <= bounds.max_matrices && bytes <= bounds.max_bytes {
                return;
            }
            let victim = slots
                .iter()
                .filter(|(_, slot)| !Arc::ptr_eq(slot, keep))
                .min_by_key(|(_, slot)| slot.last_used_sequence.load(Ordering::Relaxed))
                .map(|(key, _)| key.clone());
            match victim {
                Some(key) => {
                    slots.remove(&key);
                }
                None => return,
            }
        }
    }

    /// Drops every matrix not used in the idle time to live before `now`; returns how many went.
    /// A zero time to live drops none.
    pub fn evict_idle_at(&self, now: Instant) -> usize {
        let idle = u64::try_from(self.bounds().idle_ttl.as_millis()).unwrap_or(u64::MAX);
        if idle == 0 {
            return 0;
        }
        let now_ms = millis_at(now);
        let mut slots = self.slots();
        let before = slots.len();
        slots.retain(|_, slot| {
            slot.last_used_ms
                .load(Ordering::Relaxed)
                .saturating_add(idle)
                > now_ms
        });
        before - slots.len()
    }

    /// Matrices cached for the database file `path`.
    pub fn cached_for(&self, path: &std::path::Path) -> usize {
        self.slots().keys().filter(|key| key.0 == path).count()
    }

    /// Matrices cached.
    pub fn len(&self) -> usize {
        self.slots().len()
    }

    /// Whether nothing is cached.
    pub fn is_empty(&self) -> bool {
        self.slots().is_empty()
    }

    fn ensure_sweeper(&'static self) {
        if self.sweeper_running.swap(true, Ordering::SeqCst) {
            return;
        }
        let spawned = std::thread::Builder::new()
            .name("vector-cache-sweeper".to_string())
            .spawn(move || loop {
                std::thread::sleep(SWEEP_INTERVAL);
                self.evict_idle_at(Instant::now());
                let slots = self.slots();
                if slots.is_empty() {
                    self.sweeper_running.store(false, Ordering::SeqCst);
                    return;
                }
            });
        if spawned.is_err() {
            self.sweeper_running.store(false, Ordering::SeqCst);
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/vector_cache_tests.rs"]
mod tests;
