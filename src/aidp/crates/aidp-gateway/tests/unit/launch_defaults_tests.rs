use super::*;
use crate::models::routing_view::RoutingView;
use aidp_agents::UnenforcedRules;
use std::collections::BTreeMap;

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| value.to_string()).collect()
}

fn provider(
    id: &str,
    runner: ProviderRunner,
    found: bool,
    pickable: bool,
    tiers: &[&str],
) -> ProviderView {
    ProviderView {
        id: id.to_string(),
        builtin: false,
        runner: Some(runner),
        program: None,
        args: Vec::new(),
        models: tiers
            .iter()
            .map(|tier| (tier.to_string(), "m".to_string()))
            .collect::<BTreeMap<_, _>>(),
        env: Vec::new(),
        env_from: Vec::new(),
        unenforced_rules: UnenforcedRules::default(),
        on_subscription: false,
        found,
        session_pickable: pickable,
        version: None,
        cooldown_until: None,
        unavailable_reason: None,
        voice: None,
    }
}

fn view() -> ProviderSettingsView {
    ProviderSettingsView {
        default: Some("claude".to_string()),
        tiers: strings(&["low", "medium", "high", "fabulous"]),
        runners: Vec::new(),
        providers: vec![
            provider("claude", ProviderRunner::Claude, true, true, &[]),
            provider(
                "gemini",
                ProviderRunner::Gemini,
                true,
                true,
                &["low", "high"],
            ),
            provider("hermes", ProviderRunner::Hermes, true, true, &[]),
            provider("missing", ProviderRunner::Claude, false, true, &[]),
            provider("flow", ProviderRunner::Claude, true, false, &[]),
        ],
        routing: RoutingView {
            default: Vec::new(),
            rules: Vec::new(),
            max_utilization: 0.0,
            cooldown_minutes: 0,
        },
        secrets_writable: true,
    }
}

#[test]
fn pick_falls_back_to_the_default_when_unusable() {
    let view = view();
    assert_eq!(pick(&view, Some("gemini")).unwrap().id, "gemini");
    assert_eq!(pick(&view, Some("missing")).unwrap().id, "claude");
    assert_eq!(pick(&view, Some("flow")).unwrap().id, "claude");
    assert_eq!(pick(&view, None).unwrap().id, "claude");
}

#[test]
fn bypass_is_offered_only_to_autonomous_runners() {
    let view = view();
    let claude = resolve(&view, pick(&view, None), Vec::new(), "bypassPermissions");
    assert!(!claude.permission_modes.iter().any(|m| m == "bypass"));
    assert_eq!(claude.permission_mode, "default");
    let hermes = resolve(&view, pick(&view, Some("hermes")), Vec::new(), "plan");
    assert_eq!(hermes.permission_modes, vec!["bypass"]);
    assert_eq!(hermes.permission_mode, "bypass");
    assert!(hermes.permission_note.is_some());
}

#[test]
fn configured_mode_is_kept_when_offered() {
    let view = view();
    let gemini = resolve(&view, pick(&view, Some("gemini")), Vec::new(), "plan");
    assert_eq!(gemini.permission_mode, "plan");
    assert_eq!(gemini.permission_modes, vec!["acceptEdits", "plan"]);
    assert_eq!(gemini.tiers, vec!["low", "high"]);
    let claude = resolve(&view, pick(&view, None), Vec::new(), "auto");
    assert_eq!(claude.permission_mode, "auto");
    assert_eq!(claude.tiers.len(), 4);
}

#[test]
fn default_effort_is_resolved_per_model() {
    let view = view();
    let mut with_default = ModelChoice::new("a", &["low", "medium"]);
    with_default.default_effort = Some("medium".to_string());
    let mut stale = ModelChoice::new("b", &["low", "high"]);
    stale.default_effort = Some("ultra".to_string());
    let bare = ModelChoice::new("c", &[]);
    let out = resolve(
        &view,
        pick(&view, None),
        vec![with_default, stale, bare],
        "default",
    );
    let efforts: Vec<_> = out
        .models
        .iter()
        .map(|m| m.default_effort.clone())
        .collect();
    assert_eq!(
        efforts,
        vec![Some("medium".to_string()), Some("low".to_string()), None]
    );
    assert_eq!(out.model, None);
}

#[test]
fn a_configured_mode_is_read_in_either_spelling() {
    let view = view();
    for (configured, offered) in [
        ("accept_edits", "acceptEdits"),
        ("ask", "default"),
        ("deny_unlisted", "dontAsk"),
    ] {
        let defaults = resolve(&view, pick(&view, None), Vec::new(), configured);
        assert_eq!(defaults.permission_mode, offered);
    }
}
