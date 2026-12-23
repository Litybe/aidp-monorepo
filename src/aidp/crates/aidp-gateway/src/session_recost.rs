//! Recomputes the stored cost of finished sessions through the provider that ran them.

use std::collections::BTreeMap;
use std::sync::Arc;

use aidp_agents::config::LEGACY_PROVIDER;
use aidp_agents::AgentProvider;
use aidp_state::StateDb;
use serde::Serialize;

use crate::models::SessionQuery;
use crate::session_db;
use crate::sessions::SessionRecord;

/// One session whose stored cost the provider prices differently.
#[derive(Debug, Clone, Serialize)]
pub struct Recost {
    pub id: String,
    pub provider: String,
    pub old_usd: Option<f64>,
    pub new_usd: f64,
}

/// The cost its provider gives `record`, `None` when the record has no usage, no known provider
/// or the provider cannot tell. A record with no provider is a Claude one.
fn provider_cost(
    record: &SessionRecord,
    providers: &BTreeMap<String, Arc<dyn AgentProvider>>,
) -> Option<f64> {
    let usage = record.usage.as_ref()?.to_agent();
    providers
        .get(record.provider.as_deref().unwrap_or(LEGACY_PROVIDER))?
        .cost_usd(record.model.as_deref(), &usage, record.cost_usd)
}

/// Every session whose cost changes through its provider; they are written back only when `apply`.
pub fn recost_sessions(
    database: &StateDb,
    providers: &BTreeMap<String, Arc<dyn AgentProvider>>,
    apply: bool,
) -> anyhow::Result<Vec<Recost>> {
    let mut changes = Vec::new();
    for mut record in session_db::query(database, &SessionQuery::default()) {
        let Some(new_usd) = provider_cost(&record, providers) else {
            continue;
        };
        if record
            .cost_usd
            .is_some_and(|old| (old - new_usd).abs() < 1e-9)
        {
            continue;
        }
        changes.push(Recost {
            id: record.id.clone(),
            provider: record
                .provider
                .clone()
                .unwrap_or_else(|| LEGACY_PROVIDER.to_string()),
            old_usd: record.cost_usd,
            new_usd,
        });
        if apply {
            record.cost_usd = Some(new_usd);
            session_db::save(database, &record)?;
        }
    }
    Ok(changes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::builtin_providers::builtin_providers;
    use crate::models::TokenTotals;
    use aidp_agents::ProvidersConfig;
    use aidp_core::process_runner::ScriptedProcessRunner;

    const RECORD: &str = include_str!("../tests/fixtures/claude_permissions/session.json");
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
        let config =
            ProvidersConfig::from_config_json(&serde_json::from_str(CONFIG).unwrap()).unwrap();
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
}
