//! Vector helpers: the stored blob format and cosine similarity.

use crate::error::{MemoryError, Result};
use crate::models::constants::embedding::BYTES_PER_COMPONENT;

/// Little-endian f32 bytes of a vector, as stored in `chunk_vectors.vector`.
pub fn encode_vector(vector: &[f32]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(vector.len() * BYTES_PER_COMPONENT);
    for component in vector {
        bytes.extend_from_slice(&component.to_le_bytes());
    }
    bytes
}

/// Inverse of [`encode_vector`]; a blob that is not a whole number of f32 is refused.
pub fn decode_vector(bytes: &[u8]) -> Result<Vec<f32>> {
    if !bytes.len().is_multiple_of(BYTES_PER_COMPONENT) {
        return Err(MemoryError::Invalid(format!(
            "stored vector of {} bytes is not a list of f32",
            bytes.len()
        )));
    }
    let mut vector = Vec::with_capacity(bytes.len() / BYTES_PER_COMPONENT);
    extend_vector(&mut vector, bytes);
    Ok(vector)
}

/// Appends the f32 of a blob to `values`; trailing bytes short of one f32 are ignored.
pub fn extend_vector(values: &mut Vec<f32>, bytes: &[u8]) {
    values.extend(
        bytes
            .chunks_exact(BYTES_PER_COMPONENT)
            .map(|chunk| f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]])),
    );
}

/// Cosine similarity of two vectors; 0 when their sizes differ or one is null.
pub fn cosine(left: &[f32], right: &[f32]) -> f64 {
    if left.len() != right.len() || left.is_empty() {
        return 0.0;
    }
    let mut dot = 0.0_f64;
    let mut left_norm = 0.0_f64;
    let mut right_norm = 0.0_f64;
    for (a, b) in left.iter().zip(right) {
        dot += f64::from(*a) * f64::from(*b);
        left_norm += f64::from(*a) * f64::from(*a);
        right_norm += f64::from(*b) * f64::from(*b);
    }
    if left_norm == 0.0 || right_norm == 0.0 {
        return 0.0;
    }
    dot / (left_norm.sqrt() * right_norm.sqrt())
}

/// [`cosine`] of `query` against a stored blob without decoding it; `query_norm` is the norm of `query`.
pub fn cosine_blob(query: &[f32], query_norm: f64, blob: &[u8]) -> f64 {
    if blob.len() != query.len() * BYTES_PER_COMPONENT || query_norm == 0.0 {
        return 0.0;
    }
    let mut dot = 0.0_f64;
    let mut blob_norm = 0.0_f64;
    for (a, chunk) in query.iter().zip(blob.chunks_exact(BYTES_PER_COMPONENT)) {
        let b = f64::from(f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
        dot += f64::from(*a) * b;
        blob_norm += b * b;
    }
    if blob_norm == 0.0 {
        return 0.0;
    }
    dot / (query_norm * blob_norm.sqrt())
}

/// [`cosine_blob`] against a decoded row whose norm is `row_norm`.
pub fn cosine_row(query: &[f32], query_norm: f64, row: &[f32], row_norm: f64) -> f64 {
    if row.len() != query.len() || query_norm == 0.0 || row_norm == 0.0 {
        return 0.0;
    }
    let mut dot = 0.0_f64;
    for (a, b) in query.iter().zip(row) {
        dot += f64::from(*a) * f64::from(*b);
    }
    dot / (query_norm * row_norm)
}

/// Euclidean norm of a vector.
pub fn norm(vector: &[f32]) -> f64 {
    vector
        .iter()
        .map(|a| f64::from(*a) * f64::from(*a))
        .sum::<f64>()
        .sqrt()
}

#[cfg(test)]
#[path = "../tests/unit/vectors_tests.rs"]
mod tests;
