//! Recomputes the stored cost of finished sessions through the provider that ran them.

use std::collections::BTreeMap;
use std::sync::Arc;

use aidp_agents::config::LEGACY_PROVIDER;
use aidp_agents::AgentProvider;
use aidp_state::db::StateDb;
use serde::Serialize;

use crate::session_db;
use aidp_gateway_base::models::session_query::SessionQuery;
use aidp_gateway_base::models::session_record::SessionRecord;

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
#[path = "../tests/unit/session_recost_tests.rs"]
mod tests;
