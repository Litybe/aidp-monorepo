//! Cost, route and Pixellab figures of the runs of a ticket, read from the `runs` and
//! `run_stages` tables with SQL. Nothing is cached in memory and no run file is read.

use crate::models::constants::pixellab::MAX_RUNS_PER_TICKET;
use crate::models::pixellab_balance_report::PixellabBalanceReport;
use crate::pixellab_usage::{
    newest_of, ticket_usage_of, BalanceSnapshot, RunPixellabUsage, TicketPixellabUsage,
};
use crate::ticket_cost::StageRow;
use crate::ticket_route::route_of_parts;
use crate::vault_database::database_of_vault;
use aidp_gateway_base::models::token_totals::TokenTotals;
use aidp_state::db::StateDb;
use aidp_tickets::store::TicketStore;
use aidp_tickets::ticket_route::route_of_ticket;
use rusqlite::{params, OptionalExtension};
use serde_json::Value;
use std::path::Path;
use std::sync::Arc;

const STAGE_ROWS_SQL: &str = "SELECT s.run_id, s.stage, s.model, s.input_tokens, s.output_tokens, \
    s.cache_read_tokens, s.cache_creation_tokens \
    FROM run_stages s JOIN ( \
        SELECT run_id FROM (SELECT run_id, ROW_NUMBER() OVER (PARTITION BY repo ORDER BY run_id DESC) AS rank \
            FROM runs WHERE feature = ?1) WHERE rank <= ?2 \
    ) newest ON newest.run_id = s.run_id \
    WHERE s.source IS NOT NULL ORDER BY s.run_id DESC, s.position";
const ROUTES_SQL: &str = "SELECT run_id, route_input, pipeline_id FROM runs WHERE feature = ?1 \
    ORDER BY started_at_ms DESC, run_id DESC LIMIT ?2";
const PIXELLAB_SQL: &str = "SELECT pixellab FROM runs WHERE feature = ?1 AND pixellab IS NOT NULL \
    ORDER BY run_id DESC LIMIT ?2";
const BALANCE_SQL: &str = "SELECT pixellab_balance FROM runs WHERE pixellab_balance IS NOT NULL \
    ORDER BY json_extract(pixellab_balance, '$.recordedAt') DESC, run_id ASC LIMIT 1";

/// Read access to the run figures of one vault's state database.
pub struct RunCosts {
    database: Option<Arc<StateDb>>,
}

impl RunCosts {
    /// The figures of the database serving `vault`; empty without a vault.
    pub fn open(vault: Option<&Path>) -> Self {
        let database = vault.and_then(database_of_vault);
        RunCosts { database }
    }

    /// Figures read from a database already open.
    pub fn of(database: Arc<StateDb>) -> Self {
        RunCosts {
            database: Some(database),
        }
    }

    fn query<T: Default>(
        &self,
        work: impl FnOnce(&rusqlite::Connection) -> anyhow::Result<T>,
    ) -> T {
        let Some(database) = &self.database else {
            return T::default();
        };
        database.read(work).unwrap_or_else(|error| {
            tracing::warn!(%error, "run figures not read");
            T::default()
        })
    }

    /// The route of the newest run of `key` that holds one.
    pub fn route_of(&self, key: &str) -> Option<String> {
        self.query(|connection| {
            let mut statement = connection.prepare_cached(ROUTES_SQL)?;
            let rows = statement.query_map(params![key, MAX_RUNS_PER_TICKET as i64], |row| {
                Ok((row.get::<_, Option<String>>(1)?, row.get::<_, String>(2)?))
            })?;
            for row in rows {
                let (route_input, pipeline) = row?;
                if let Some(route) = route_of_parts(route_input.as_deref(), &pipeline) {
                    return Ok(Some(route));
                }
            }
            Ok(None)
        })
    }

    /// The route of run `run_id` of ticket `key`.
    pub fn route_of_run(&self, key: &str, run_id: &str) -> Option<String> {
        self.query(|connection| {
            let found = connection
                .query_row(
                    "SELECT route_input, pipeline_id FROM runs WHERE run_id = ?1 AND feature = ?2",
                    params![run_id, key],
                    |row| Ok((row.get::<_, Option<String>>(0)?, row.get::<_, String>(1)?)),
                )
                .optional()?;
            Ok(found.and_then(|(route_input, pipeline)| {
                route_of_parts(route_input.as_deref(), &pipeline)
            }))
        })
    }

    /// The stage rows of the newest runs of `key`, [`MAX_RUNS_PER_TICKET`] per repo.
    pub fn stage_rows(&self, key: &str) -> Vec<StageRow> {
        self.query(|connection| {
            let mut statement = connection.prepare_cached(STAGE_ROWS_SQL)?;
            let rows = statement.query_map(params![key, MAX_RUNS_PER_TICKET as i64], |row| {
                let count = |index: usize| -> rusqlite::Result<u64> {
                    Ok(u64::try_from(row.get::<_, i64>(index)?).unwrap_or(0))
                };
                Ok(StageRow {
                    run_id: row.get(0)?,
                    stage: row.get(1)?,
                    model: row.get(2)?,
                    tokens: TokenTotals {
                        input: count(3)?,
                        output: count(4)?,
                        cache_read: count(5)?,
                        cache_create: count(6)?,
                    },
                })
            })?;
            Ok(rows.collect::<Result<Vec<_>, _>>()?)
        })
    }

    /// The Pixellab usage of ticket `key`.
    pub fn pixellab_of(&self, key: &str) -> TicketPixellabUsage {
        let runs: Vec<RunPixellabUsage> = self.query(|connection| {
            let mut statement = connection.prepare_cached(PIXELLAB_SQL)?;
            let rows = statement.query_map(params![key, MAX_RUNS_PER_TICKET as i64], |row| {
                row.get::<_, String>(0)
            })?;
            let mut runs = Vec::new();
            for row in rows {
                if let Ok(usage) = serde_json::from_str(&row?) {
                    runs.push(usage);
                }
            }
            Ok(runs)
        });
        ticket_usage_of(key, runs.into_iter())
    }

    /// The newest balance any run recorded.
    pub fn latest_balance(&self) -> Option<BalanceSnapshot> {
        let texts: Vec<String> = self.query(|connection| {
            let mut statement = connection.prepare_cached(BALANCE_SQL)?;
            let rows = statement.query_map([], |row| row.get::<_, String>(0))?;
            Ok(rows.collect::<Result<Vec<_>, _>>()?)
        });
        newest_of(
            texts
                .iter()
                .filter_map(|text| serde_json::from_str::<BalanceSnapshot>(text).ok()),
        )
    }
}

/// The route name of a ticket: its note when the vault has one, else the route of its latest
/// run in the index, else `fallback` (its sessions' template).
pub(crate) fn route_of_key_in(
    index: &RunCosts,
    store: Option<&TicketStore>,
    key: &str,
    fallback: impl FnOnce() -> Option<String>,
) -> Option<String> {
    let from_note = store
        .and_then(|store| {
            let (ticket, _, _) = store.get(key).ok()?;
            route_of_ticket(&ticket, &store.config().github.label_prefix)
        })
        .map(|route| route.as_str().to_string());
    from_note.or_else(|| index.route_of(key)).or_else(fallback)
}

/// `GET /api/pixellab/balance`: the last known balance, its date and the configured reserve.
/// `balance` is `null` until an art stage has recorded one; the daemon never asks Pixellab itself.
pub fn balance_report(vault: Option<&Path>) -> Value {
    let reserve = vault.map_or(0.0, |vault| {
        aidp_tickets::config::load(vault)
            .budget
            .pixellab
            .min_reserve
    });
    let snapshot = RunCosts::open(vault).latest_balance();
    let below_reserve = snapshot
        .as_ref()
        .and_then(|found| found.amount)
        .is_some_and(|amount| reserve > 0.0 && amount < reserve);
    let (balance, raw, recorded_at, run_id) = match snapshot {
        Some(found) => (
            found.amount,
            Some(found.raw),
            Some(found.recorded_at),
            Some(found.run_id),
        ),
        None => (None, None, None, None),
    };
    serde_json::json!(PixellabBalanceReport {
        balance,
        below_reserve,
        min_reserve: reserve,
        raw,
        recorded_at,
        run_id,
    })
}

#[cfg(test)]
#[path = "../tests/unit/run_costs_tests.rs"]
mod tests;
