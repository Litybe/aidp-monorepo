//! The report of every gateway JSON document that exists but cannot be read.

use crate::store::UnreadableDocument;
use std::path::Path;

/// Every gateway JSON document under `state_dir` that exists but cannot be read.
pub fn unreadable_documents(state_dir: &Path) -> Vec<UnreadableDocument> {
    [
        crate::automations::document_error(state_dir),
        crate::projects::document_error(state_dir),
        crate::presets::document_error(state_dir),
        crate::queue::document_error(state_dir),
        crate::doctor::store::document_error(state_dir),
        crate::pr_marks::document_error(state_dir),
        crate::pr_fix_tracking::document_error(state_dir),
        crate::pr_drafts::document_error(state_dir),
        crate::pr_viewed::document_error(state_dir),
        crate::pr_attention::document_error(state_dir),
        crate::mcp_hub_store::document_error(state_dir),
        crate::memory_ingest::document_error(state_dir),
    ]
    .into_iter()
    .flatten()
    .collect()
}

#[cfg(test)]
#[path = "../tests/unit/unreadable_documents_tests.rs"]
mod tests;
