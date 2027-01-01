//! How a batched import is cut.

/// Batch size, early stop and the `meta` key that keeps the progress.
pub struct ImportBatches<'a> {
    pub progress_key: &'a str,
    pub size: usize,
    pub stop_after: Option<usize>,
}
