//! Chunk vectors of one project and model as a contiguous matrix, cached per database file.

use crate::error::Result;
use crate::models::constants::embedding::{BYTES_PER_COMPONENT, MIN_COSINE, SCAN_PRUNE_FACTOR};
use crate::models::enums::Source;
use crate::retriever::project_scope;
use crate::store::MemoryStore;
use crate::vectors::{cosine_row, norm};
use rusqlite::Connection;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Instant;

type Slot = Arc<Mutex<Option<(i64, Arc<VectorMatrix>)>>>;
type CacheKey = (PathBuf, String, String, usize);

static CACHE: LazyLock<Mutex<HashMap<CacheKey, Slot>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

const GENERATION_SQL: &str = "SELECT value FROM vector_generation WHERE id = 1";

/// The vectors of one model that a project can search, row `i` being chunk `ids[i]`.
pub struct VectorMatrix {
    dim: usize,
    ids: Vec<i64>,
    sources: Vec<Source>,
    norms: Vec<f64>,
    values: Vec<f32>,
}

impl VectorMatrix {
    /// Reads, in one ordered scan, the vectors of `model` of the chunks in the scope of `project`.
    pub fn load(connection: &Connection, project: &str, model: &str, dim: usize) -> Result<Self> {
        let sql = format!(
            "SELECT v.chunk_id, c.source, v.vector FROM chunk_vectors v \
             CROSS JOIN chunks c ON c.rowid = v.chunk_id \
             WHERE v.model = ?2 AND {scope} ORDER BY v.chunk_id",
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
        };
        while let Some(row) = rows.next()? {
            let blob = row.get_ref(2)?.as_blob().map_err(rusqlite::Error::from)?;
            if blob.len() != dim * BYTES_PER_COMPONENT {
                continue;
            }
            let Ok(source) = Source::parse(&row.get::<_, String>(1)?) else {
                continue;
            };
            let start = matrix.values.len();
            matrix.values.extend(
                blob.chunks_exact(BYTES_PER_COMPONENT)
                    .map(|bytes| f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])),
            );
            matrix.norms.push(norm(&matrix.values[start..]));
            matrix.ids.push(row.get(0)?);
            matrix.sources.push(source);
        }
        Ok(matrix)
    }

    /// Number of vectors.
    pub fn len(&self) -> usize {
        self.ids.len()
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

/// The matrix of `project` and `model`, reloaded only when a write changed the vectors since it was built.
/// A database without a file is read each time.
pub fn matrix_for(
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
    let slot = CACHE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .entry(key)
        .or_default()
        .clone();
    let mut guard = slot.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    store.read(|connection| {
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
    })
}

#[cfg(test)]
#[path = "../tests/unit/vector_cache_tests.rs"]
mod tests;
