//! What identifies one batched legacy import.

use std::path::Path;

/// An import run once: its word in the logs, its `meta` marker, its failure kind and its source.
pub struct BatchedImport<'a> {
    pub label: &'a str,
    pub marker: &'a str,
    pub kind: &'a str,
    pub source: &'a Path,
}
