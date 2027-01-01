use super::*;
use crate::builtin_providers::builtin_providers;
use aidp_agents::ProvidersConfig;
use aidp_core::process_runner::ScriptedProcessRunner;
use aidp_gateway_base::models::token_totals::TokenTotals;

const RECORD: &str = include_str!("../fixtures/claude_permissions/session.json");
const CONFIG: &str = r#"{"providers":{"free":{"runner":"claude","env":{"ANTHROPIC_BASE_URL":"http://127.0.0.1:4000"}}}}"#;
const CLI_COST: f64 = 12.5;

fn session(id: &str, provider: Option<&str>) -> SessionRecord {
    let mut record: SessionRecord = serde_json::from_str(RECORD).unwrap();
    record.id = id.to_string();
    record.provider = provider.map(str::to_string);
    record.model = Some("local-model".to_string());
    record.cost_usd = Some(CLI_COST);
    record.usage = Some(TokenTotals {
        input: 1000,
        output: 1000,
        ..TokenTotals::default()
    });
    record
}

fn cost_of(database: &StateDb, id: &str) -> Option<f64> {
    session_db::get(database, id).unwrap().cost_usd
}

/// A dry run reports and writes nothing; `apply` zeroes the alias session and keeps the real Claude one.
#[test]
fn dry_run_changes_nothing_and_apply_rewrites_only_the_alias() {
    let database = StateDb::open_in_memory().unwrap();
    session_db::save(&database, &session("alias", Some("free"))).unwrap();
    session_db::save(&database, &session("real", None)).unwrap();
    let config = ProvidersConfig::from_config_json(&serde_json::from_str(CONFIG).unwrap()).unwrap();
    let providers = builtin_providers(Arc::new(ScriptedProcessRunner::new()), &config);

    let dry = recost_sessions(&database, &providers, false).unwrap();
    assert_eq!(
        (dry.len(), dry[0].id.as_str(), dry[0].new_usd),
        (1, "alias", 0.0)
    );
    assert_eq!(cost_of(&database, "alias"), Some(CLI_COST));

    recost_sessions(&database, &providers, true).unwrap();
    assert_eq!(cost_of(&database, "alias"), Some(0.0));
    assert_eq!(cost_of(&database, "real"), Some(CLI_COST));
}
