//! Freezes the knowledge block of each agent stage, so every re-emit of a run gives the same prompt.

use super::db::update_state;
use super::RunState;
use crate::context_provider::ContextProvider;
use crate::models::constants::knowledge_context::{
    DEFAULT_KNOWLEDGE_AGENT, ISSUE_INPUT_KEYS, ISSUE_TEXT_INPUT_KEYS, ISSUE_TEXT_MAX_CHARS,
};
use crate::models::knowledge_settings::KnowledgeSettings;
use crate::models::stage_context_request::StageContextRequest;
use crate::pipeline::{Pipeline, Stage};

fn input_text(state: &RunState, keys: &[&str]) -> Option<String> {
    keys.iter().find_map(|key| {
        state
            .inputs
            .get(*key)
            .and_then(serde_json::Value::as_str)
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(str::to_string)
    })
}

/// The request for `stage`, from the run inputs and the pipeline `settings.knowledge`.
pub fn stage_context_request(
    state: &RunState,
    settings: &KnowledgeSettings,
    stage: &Stage,
) -> StageContextRequest {
    StageContextRequest {
        project_root: state.workspace_root.clone(),
        stage_id: stage.name.clone(),
        stage_description: stage.description.trim().to_string(),
        agent_type: stage
            .agent
            .clone()
            .unwrap_or_else(|| DEFAULT_KNOWLEDGE_AGENT.to_string()),
        route: settings.route,
        issue: input_text(state, &ISSUE_INPUT_KEYS),
        issue_text: input_text(state, &ISSUE_TEXT_INPUT_KEYS)
            .map(|text| text.chars().take(ISSUE_TEXT_MAX_CHARS).collect()),
        budget_tokens: settings.budget,
    }
}

fn agent_stages(pipe: &Pipeline) -> impl Iterator<Item = &Stage> {
    pipe.stages
        .iter()
        .flat_map(|stage| std::iter::once(stage).chain(stage.body.iter()))
        .filter(|stage| !stage.is_loop() && !stage.is_composite())
}

/// Fills `RunState::stage_knowledge` for the stages `settings.knowledge` covers and that are not
/// frozen yet, without saving. Returns how many stages it filled; nothing without a provider.
pub fn fill_stage_knowledge(
    state: &mut RunState,
    pipe: &Pipeline,
    provider: Option<&dyn ContextProvider>,
) -> usize {
    let settings = KnowledgeSettings::from_settings(&pipe.settings);
    let Some(provider) = provider.filter(|_| settings.enabled) else {
        return 0;
    };
    let pending: Vec<&Stage> = agent_stages(pipe)
        .filter(|stage| {
            settings.covers(&stage.name) && !state.stage_knowledge.contains_key(&stage.name)
        })
        .collect();
    let requests: Vec<StageContextRequest> = pending
        .iter()
        .map(|stage| stage_context_request(state, &settings, stage))
        .collect();
    let blocks = provider.stage_contexts(&requests);
    for (stage, block) in pending.iter().zip(blocks) {
        state
            .stage_knowledge
            .insert(stage.name.clone(), block.unwrap_or_default());
    }
    pending.len()
}

/// [`fill_stage_knowledge`] on a copy (the provider may be slow), then freezes the blocks it
/// filled in the stored state; a stage another writer froze meanwhile keeps its block.
pub fn ensure_stage_knowledge(
    state: &mut RunState,
    pipe: &Pipeline,
    provider: Option<&dyn ContextProvider>,
) -> anyhow::Result<()> {
    let mut filled = state.clone();
    if fill_stage_knowledge(&mut filled, pipe, provider) == 0 {
        return Ok(());
    }
    update_state(state, |fresh| {
        for (stage, block) in filled.stage_knowledge {
            fresh.stage_knowledge.entry(stage).or_insert(block);
        }
        Ok(())
    })
}

#[cfg(test)]
#[path = "../../tests/unit/stage_knowledge_tests.rs"]
mod tests;
