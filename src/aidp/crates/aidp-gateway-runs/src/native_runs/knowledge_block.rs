//! The compile-time knowledge block of a native run, frozen by its executor before the first stage.

use super::state::RunStore;
use aidp_core::pipeline;
use aidp_core::{models::run_state::RunState, run};
use aidp_memory::{
    embedder::Embedder, models::shared_embedder::SharedEmbedder,
    stage_context::KnowledgeContextProvider,
};
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

/// Fills `state.stage_knowledge` when the pipeline enables `settings.knowledge`, without saving.
/// Returns how many stages it filled.
///
/// `embedder` is the daemon's own running model, never a call back to the daemon: without it the
/// search is lexical. A failure is logged and leaves the prompts without the block.
pub fn freeze(
    gateway_dir: &Path,
    vault_root: Option<&Path>,
    embedder: Option<Arc<dyn Embedder>>,
    state: &mut RunState,
) -> usize {
    let pipe = match pipeline::load(&state.pipeline_path) {
        Ok(pipe) => pipe,
        Err(error) => {
            tracing::warn!(%error, "knowledge block skipped: pipeline not loaded");
            return 0;
        }
    };
    let provider = KnowledgeContextProvider::new(gateway_dir)
        .with_vault(vault_root.map(Path::to_path_buf))
        .with_embedder_loader(move |_| {
            embedder
                .clone()
                .map(|shared| Box::new(SharedEmbedder(shared)) as Box<dyn Embedder>)
        });
    run::fill_stage_knowledge(state, &pipe, Some(&provider))
}

/// Freezes the missing blocks of the run held by `store`: the search runs on a copy of the state,
/// then only the stages still unfrozen are merged and saved through the store.
pub fn freeze_store(
    gateway_dir: &Path,
    vault_root: Option<&Path>,
    embedder: Option<Arc<dyn Embedder>>,
    store: &RunStore,
) {
    let started = Instant::now();
    let mut copy = store.state();
    let frozen = freeze(gateway_dir, vault_root, embedder, &mut copy);
    if frozen == 0 {
        return;
    }
    if let Err(error) = store.merge_stage_knowledge(copy.stage_knowledge) {
        tracing::warn!(%error, "knowledge block not frozen");
        return;
    }
    tracing::info!(
        run_id = %copy.run_id,
        elapsed_ms = started.elapsed().as_millis() as u64,
        stages_frozen = frozen,
        "knowledge block frozen"
    );
}

#[cfg(test)]
#[path = "../../tests/unit/knowledge_block_tests.rs"]
mod tests;
