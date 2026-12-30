//! What the Hermes state database tells about a session: the cost of its tree, whether it is archived.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use aidp_agents::{ModelPrice, TokenUsage};
use rusqlite::{Connection, OpenFlags, OptionalExtension};

use crate::models::constants::hermes_cost::{
    BUSY_TIMEOUT, FREE_BILLING_PROVIDER, HERMES_DIR, HERMES_HIDDEN_DIR, HERMES_HOME_ENV, HOME_ENV,
    LOCAL_APP_DATA_ENV, PRICE_EFFORT_SUFFIXES, SESSION_ARCHIVED_QUERY, SESSION_TREE_QUERY,
    STATE_DB_FILE, SUBAGENT_USAGES_QUERY, USER_PROFILE_ENV,
};
use crate::models::{HermesSessionCostRow, HermesSubagentUsage};

/// `$HERMES_HOME`, else `%LOCALAPPDATA%/hermes`, else `~/.hermes`.
pub(crate) fn hermes_home(lookup: impl Fn(&str) -> Option<String>) -> Option<PathBuf> {
    lookup(HERMES_HOME_ENV)
        .map(PathBuf::from)
        .or_else(|| lookup(LOCAL_APP_DATA_ENV).map(|dir| Path::new(&dir).join(HERMES_DIR)))
        .or_else(|| {
            lookup(HOME_ENV)
                .or_else(|| lookup(USER_PROFILE_ENV))
                .map(|dir| Path::new(&dir).join(HERMES_HIDDEN_DIR))
        })
}

pub fn state_db_path(lookup: impl Fn(&str) -> Option<String>) -> Option<PathBuf> {
    Some(hermes_home(lookup)?.join(STATE_DB_FILE))
}

/// The price of `model` in `prices`: exact name, without its `provider/` prefix, then without its effort suffix.
fn price_of<'a>(prices: &'a BTreeMap<String, ModelPrice>, model: &str) -> Option<&'a ModelPrice> {
    let bare = model.rsplit('/').next().unwrap_or(model);
    let unsuffixed = PRICE_EFFORT_SUFFIXES
        .iter()
        .find_map(|suffix| bare.strip_suffix(suffix))
        .unwrap_or(bare);
    [model, bare, unsuffixed]
        .into_iter()
        .find_map(|name| prices.get(name))
}

impl HermesSessionCostRow {
    fn usage(&self) -> TokenUsage {
        TokenUsage {
            input: self.input,
            output: self.output,
            cache_creation: self.cache_write,
            cache_read: self.cache_read,
        }
    }

    /// Free providers cost nothing, a model priced by the entry costs that price, else what Hermes estimated.
    fn cost(&self, prices: &BTreeMap<String, ModelPrice>) -> f64 {
        if self.billing_provider == FREE_BILLING_PROVIDER {
            return 0.0;
        }
        price_of(prices, &self.model).map_or(self.estimated_cost_usd, |price| {
            price.cost_of(&self.usage())
        })
    }
}

fn open_read_only(database: &Path) -> Result<Connection, rusqlite::Error> {
    let connection = Connection::open_with_flags(
        database,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    connection.busy_timeout(BUSY_TIMEOUT)?;
    Ok(connection)
}

/// Whether Hermes archived each of `session_ids`; a session it does not know is absent.
pub fn archived_sessions(
    database: &Path,
    session_ids: &[String],
) -> Result<HashMap<String, bool>, rusqlite::Error> {
    let connection = open_read_only(database)?;
    let mut statement = connection.prepare(SESSION_ARCHIVED_QUERY)?;
    let mut archived = HashMap::new();
    for id in session_ids {
        if let Some(flag) = statement.query_row([id], |row| row.get(0)).optional()? {
            archived.insert(id.clone(), flag);
        }
    }
    Ok(archived)
}

/// The summed usage and cost of `session_id` and all its descendants; `None` when the session is unknown.
pub fn session_tree_cost(
    database: &Path,
    session_id: &str,
    prices: &BTreeMap<String, ModelPrice>,
) -> Result<Option<(TokenUsage, f64)>, rusqlite::Error> {
    let connection = open_read_only(database)?;
    let mut statement = connection.prepare(SESSION_TREE_QUERY)?;
    let rows = statement
        .query_map([session_id], |row| {
            Ok(HermesSessionCostRow {
                model: row.get(0)?,
                billing_provider: row.get(1)?,
                input: row.get(2)?,
                output: row.get(3)?,
                cache_read: row.get(4)?,
                cache_write: row.get(5)?,
                estimated_cost_usd: row.get(6)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    if rows.is_empty() {
        return Ok(None);
    }
    let mut total = TokenUsage::default();
    let mut cost = 0.0;
    for row in &rows {
        let usage = row.usage();
        total.input += usage.input;
        total.output += usage.output;
        total.cache_creation += usage.cache_creation;
        total.cache_read += usage.cache_read;
        cost += row.cost(prices);
    }
    Ok(Some((total, cost)))
}

/// Direct child sub-agent sessions of `parent_session_id` with their usage and estimated cost.
pub fn subagent_usages(
    database: &Path,
    parent_session_id: &str,
    prices: &BTreeMap<String, ModelPrice>,
) -> Result<Vec<HermesSubagentUsage>, rusqlite::Error> {
    let connection = open_read_only(database)?;
    let mut statement = connection.prepare(SUBAGENT_USAGES_QUERY)?;
    let rows = statement
        .query_map([parent_session_id], |row| {
            let id: String = row.get(0)?;
            let model: String = row.get(1)?;
            let billing_provider: String = row.get(2)?;
            let started_at: Option<f64> = row.get(3)?;
            let cost_row = HermesSessionCostRow {
                model: model.clone(),
                billing_provider,
                input: row.get(4)?,
                output: row.get(5)?,
                cache_read: row.get(6)?,
                cache_write: row.get(7)?,
                estimated_cost_usd: row.get(8)?,
            };
            let cost_usd = cost_row.cost(prices);
            let started_at_ms = started_at
                .filter(|secs| secs.is_finite() && *secs > 0.0)
                .map(|secs| (secs * 1000.0) as u64);
            Ok(HermesSubagentUsage {
                id,
                model: (!model.is_empty()).then_some(model),
                started_at_ms,
                input_tokens: cost_row.input,
                output_tokens: cost_row.output,
                cache_read_tokens: cost_row.cache_read,
                cache_write_tokens: cost_row.cache_write,
                cost_usd,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

#[cfg(test)]
#[path = "../tests/unit/hermes_cost_tests.rs"]
mod tests;
