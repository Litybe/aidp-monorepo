use super::*;
use aidp_testkit::temp_workspace::TempWorkspace;

const PIPELINE: &str = r#"
version: 5
id: t
stages:
  - name: plan
    agent: planner
    model: opus
  - name: implement
  - name: review
    model: sonnet
  - name: report
"#;

const CONFIG: &str =
    "models:\n  code:\n    report: haiku\n    review: opus\n  art:\n    review: sonnet\n";

fn pipe() -> Pipeline {
    serde_yaml::from_str(PIPELINE).unwrap()
}

fn vault_with_config(tag: &str) -> TempWorkspace {
    let vault = TempWorkspace::new(tag);
    std::fs::write(vault.path().join("config.yaml"), CONFIG).unwrap();
    vault
}

fn state_for_route(route: Option<&str>) -> RunState {
    let mut state = RunState::default();
    if let Some(route) = route {
        state
            .inputs
            .insert(INPUT_ROUTE.to_string(), serde_json::json!(route));
    }
    state
}

#[test]
fn policy_is_read_from_the_vault_config() {
    let vault = vault_with_config("policy-read");
    let policy = load_policy(&vault.path().join("config.yaml"));
    assert_eq!(policy["code"]["report"], ModelTier::Low);
    assert_eq!(policy["art"]["review"], ModelTier::Medium);
}

#[test]
fn missing_or_invalid_config_gives_an_empty_policy() {
    let vault = TempWorkspace::new("policy-missing");
    let file = vault.path().join("config.yaml");
    assert!(load_policy(&file).is_empty());
    std::fs::write(&file, "models:\n  code:\n    report: gigantic\n").unwrap();
    assert!(load_policy(&file).is_empty());
}

#[test]
fn apply_pins_the_stages_of_the_input_route() {
    let vault = vault_with_config("policy-apply");
    let mut state = state_for_route(Some("code"));
    assert_eq!(
        apply(
            &mut state,
            Some(&vault.path().join("config.yaml")),
            &BTreeMap::new()
        ),
        2
    );
    assert_eq!(state.model_overrides["report"], ModelTier::Low);
    assert_eq!(state.model_overrides["review"], ModelTier::High);
}

#[test]
fn apply_without_a_route_pins_nothing() {
    let vault = vault_with_config("policy-no-route");
    let mut state = state_for_route(None);
    assert_eq!(
        apply(
            &mut state,
            Some(&vault.path().join("config.yaml")),
            &BTreeMap::new()
        ),
        0
    );
}

#[test]
fn cli_override_wins_over_the_policy() {
    let vault = vault_with_config("policy-cli");
    let mut state = state_for_route(Some("code"));
    let cli = parse_cli_overrides(&["report=opus".to_string()]).unwrap();
    apply(&mut state, Some(&vault.path().join("config.yaml")), &cli);
    assert_eq!(state.model_overrides["report"], ModelTier::High);
    assert_eq!(state.model_overrides["review"], ModelTier::High);
}

#[test]
fn malformed_cli_override_is_refused() {
    assert!(parse_cli_overrides(&["report".to_string()]).is_err());
    assert!(parse_cli_overrides(&["=opus".to_string()]).is_err());
    assert!(parse_cli_overrides(&["report=gigantic".to_string()]).is_err());
}

#[test]
fn effective_tiers_follow_override_then_template_then_the_lowest() {
    let overrides = BTreeMap::from([("report".to_string(), ModelTier::Low)]);
    let tiers: BTreeMap<String, ModelTier> =
        effective_tiers(&pipe(), &overrides).into_iter().collect();
    assert_eq!(tiers["plan"], ModelTier::High);
    assert_eq!(tiers["implement"], ModelTier::Low);
    assert_eq!(tiers["review"], ModelTier::Medium);
    assert_eq!(tiers["report"], ModelTier::Low);
}

#[test]
fn a_run_is_heavy_while_an_opus_stage_remains() {
    assert!(is_heavy(&pipe(), &BTreeMap::new()));
    let downgraded = BTreeMap::from([("plan".to_string(), ModelTier::Medium)]);
    assert!(!is_heavy(&pipe(), &downgraded));
}

#[test]
fn the_provider_alias_table_covers_every_tier_with_the_same_alias() {
    let table = aidp_agents::models::constants::model_tier::TIER_ALIASES;
    assert_eq!(table.len(), ModelTier::ALL.len());
    for tier in ModelTier::ALL {
        assert!(table.contains(&(tier.as_str(), tier.claude_alias())));
    }
}

#[test]
fn legacy_claude_aliases_still_deserialize_and_serialize_as_tier_names() {
    for (legacy, tier) in [
        ("haiku", ModelTier::Low),
        ("sonnet", ModelTier::Medium),
        ("opus", ModelTier::High),
        ("fable", ModelTier::Fabulous),
    ] {
        assert_eq!(serde_yaml::from_str::<ModelTier>(legacy).unwrap(), tier);
        assert_eq!(
            serde_yaml::from_str::<ModelTier>(tier.as_str()).unwrap(),
            tier
        );
        assert_eq!(tier.claude_alias(), legacy);
    }
    assert_eq!(serde_json::to_string(&ModelTier::High).unwrap(), "\"high\"");
    assert_eq!(
        parse_cli_overrides(&["a=opus".to_string()]).unwrap()["a"],
        ModelTier::High
    );
}

#[test]
fn opus_and_fable_tiers_are_heavy() {
    assert!(ModelTier::High.is_heavy());
    assert!(ModelTier::Fabulous.is_heavy());
    assert!(!ModelTier::Medium.is_heavy());
    assert!(!ModelTier::Low.is_heavy());
    let fable = BTreeMap::from([("executor".to_string(), ModelTier::Fabulous)]);
    assert!(is_heavy(&pipe(), &fable));
}

#[test]
fn an_unreadable_or_invalid_config_is_warned_with_its_path() {
    let vault = TempWorkspace::new("policy-warned");
    let file = vault.path().join("config.yaml");
    assert_eq!(
        crate::captured_logs::logs_of(|| assert!(load_policy(&file).is_empty())),
        ""
    );
    for bytes in [&b"models: [unclosed"[..], &[0xC3, 0x28]] {
        std::fs::write(&file, bytes).unwrap();
        let logs = crate::captured_logs::logs_of(|| assert!(load_policy(&file).is_empty()));
        assert!(
            logs.contains("WARN") && logs.contains("config.yaml"),
            "{logs}"
        );
    }
}
