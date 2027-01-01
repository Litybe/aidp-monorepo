//! `GET /api/sessions/launch-defaults?provider=<id>`: the provider, models, efforts, permission modes
//! and tiers a front offers for a new session, resolved once here for every front.

use crate::models::constants::launch_defaults::*;
use crate::models::provider_settings_view::ProviderSettingsView;
use crate::models::provider_view::ProviderView;
use aidp_agents::config::CLAUDE_PROVIDER;
use aidp_agents::{models::enums::permission_mode::PermissionMode, ProviderRunner};
use aidp_api_types::{LaunchDefaults, ModelChoice};

/// The spelling a front offers and sends back: the old names, except `bypass`.
const fn offered_spelling(mode: PermissionMode) -> &'static str {
    match mode {
        PermissionMode::Bypass => mode.as_wire_str(),
        _ => mode.legacy_wire_str(),
    }
}

fn spellings(modes: &[PermissionMode]) -> Vec<String> {
    modes
        .iter()
        .map(|mode| offered_spelling(*mode).to_string())
        .collect()
}

fn first_effort(choice: &ModelChoice) -> Option<String> {
    choice
        .default_effort
        .clone()
        .filter(|effort| choice.accepts(effort))
        .or_else(|| choice.efforts.first().cloned())
}

fn capabilities(runner: Option<ProviderRunner>) -> (Vec<String>, Option<&'static str>) {
    match runner {
        Some(ProviderRunner::Antigravity) => (
            spellings(&AUTONOMOUS_MODES),
            Some("toujours autonome : validation manuelle non supportée"),
        ),
        Some(ProviderRunner::Hermes) => (
            spellings(&AUTONOMOUS_MODES),
            Some("toujours autonome (--yolo) : validation manuelle non supportée"),
        ),
        Some(ProviderRunner::Gemini) => (spellings(&GEMINI_MODES), Some(NOTE_GEMINI)),
        Some(ProviderRunner::Claude) | None => (spellings(&PermissionMode::OFFERED), None),
    }
}

pub fn supports_plan(runner: Option<ProviderRunner>) -> bool {
    let plan = offered_spelling(PermissionMode::Plan);
    capabilities(runner).0.iter().any(|mode| mode == plan)
}

/// The provider a launch targets: `requested` when it is installed and pickable, else the configured default.
pub fn pick<'a>(
    view: &'a ProviderSettingsView,
    requested: Option<&str>,
) -> Option<&'a ProviderView> {
    let found = |id: &str| view.providers.iter().find(|p| p.found && p.id == id);
    requested
        .and_then(|id| found(id).filter(|p| p.session_pickable))
        .or_else(|| view.default.as_deref().and_then(found))
}

/// Defaults for `provider` (`None`: no provider found, the built-in one). `configured_mode` is the
/// `sessions.default_permission_mode` setting.
pub fn resolve(
    view: &ProviderSettingsView,
    provider: Option<&ProviderView>,
    models: Vec<ModelChoice>,
    configured_mode: &str,
) -> LaunchDefaults {
    let (all, note) = capabilities(provider.and_then(|p| p.runner));
    let bypass = offered_spelling(PermissionMode::Bypass);
    let manual: Vec<String> = all.iter().filter(|mode| *mode != bypass).cloned().collect();
    let offered = if manual.is_empty() { all } else { manual };
    let wanted = match PermissionMode::parse(configured_mode) {
        Some(mode) => offered_spelling(mode),
        None => configured_mode,
    };
    let permission_mode = if offered.iter().any(|mode| mode == wanted) {
        wanted.to_string()
    } else {
        offered
            .first()
            .cloned()
            .unwrap_or_else(|| offered_spelling(PermissionMode::Default).to_string())
    };
    let own: Vec<&String> = provider
        .map(|p| p.models.keys().collect())
        .unwrap_or_default();
    let tiers = view
        .tiers
        .iter()
        .filter(|tier| own.is_empty() || own.contains(tier))
        .cloned()
        .collect();
    LaunchDefaults {
        provider: provider
            .map(|p| p.id.clone())
            .unwrap_or_else(|| CLAUDE_PROVIDER.to_string()),
        model: None,
        models: models
            .into_iter()
            .map(|mut choice| {
                choice.default_effort = first_effort(&choice);
                choice
            })
            .collect(),
        permission_modes: offered,
        permission_mode,
        permission_note: note.map(str::to_string),
        tiers,
    }
}

#[cfg(test)]
#[path = "../tests/unit/launch_defaults_tests.rs"]
mod tests;
