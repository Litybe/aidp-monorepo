//! Cosine of a query vector against the stored vectors of the active memories.

use crate::embedder::Embedder;
use crate::embedding_index::embedding_text;
use crate::error::Result;
use crate::manager::MemoryManager;
use crate::models::constants::schema::{MEMORY_CHUNK_PREFIX, MEMORY_ID_PREFIX};
use crate::models::duplicate_verdict::DuplicateVerdict;
use crate::models::enums::{memory_status::MemoryStatus, source::Source};
use crate::models::new_memory::NewMemory;
use crate::vectors::{cosine_blob, norm};
use rusqlite::params;

impl MemoryManager<'_> {
    /// `(memory id, cosine)` of every active memory of `project` and `also` embedded by `model`, best first.
    pub(crate) fn vector_scores(
        &self,
        project: &str,
        also: &str,
        model: &str,
        query: &[f32],
    ) -> Result<Vec<(String, f64)>> {
        let query_norm = norm(query);
        let mut scores = self.store.read(|connection| {
            let mut statement = connection.prepare(
                "SELECT c.id, v.vector FROM chunk_vectors v JOIN chunks c ON c.rowid = v.chunk_id                  WHERE c.source = ?1 AND v.model = ?2 AND c.project IN (?3, ?4) \
                 AND c.id IN (SELECT ?5 || m.num FROM memories m WHERE m.project = c.project AND m.status = ?6)",
            )?;
            let mut rows = statement.query(params![
                Source::Memory.as_str(),
                model,
                project,
                also,
                format!("{MEMORY_CHUNK_PREFIX}{MEMORY_ID_PREFIX}"),
                MemoryStatus::Active.as_str()
            ])?;
            let mut scores = Vec::new();
            while let Some(row) = rows.next()? {
                let chunk: String = row.get(0)?;
                let blob: Vec<u8> = row.get(1)?;
                scores.push((chunk, cosine_blob(query, query_norm, &blob)));
            }
            Ok(scores)
        })?;
        scores.sort_by(|left, right| right.1.total_cmp(&left.1));
        Ok(scores
            .into_iter()
            .filter_map(|(chunk, score)| {
                chunk
                    .strip_prefix(MEMORY_CHUNK_PREFIX)
                    .map(|id| (id.to_string(), score))
            })
            .collect())
    }

    /// How `new` relates by vector to the memories of its project; `Fresh` when nothing can be compared.
    pub(crate) fn vector_verdict(
        &self,
        embedder: &dyn Embedder,
        new: &NewMemory,
    ) -> DuplicateVerdict {
        let text = embedding_text(&new.title, &new.text);
        let scores = embedder
            .embed(&[text.as_str()])
            .and_then(|vectors| match vectors.into_iter().next() {
                Some(query) => self
                    .vector_scores(&new.project, &new.project, embedder.model_id(), &query)
                    .map(Some),
                None => Ok(None),
            })
            .unwrap_or_else(|error| {
                tracing::warn!(project = %new.project, %error, "duplicates not compared by vector");
                None
            });
        scores
            .and_then(|scores| scores.into_iter().next())
            .map_or(DuplicateVerdict::Fresh, |(id, score)| {
                DuplicateVerdict::classify(score, id)
            })
    }
}
