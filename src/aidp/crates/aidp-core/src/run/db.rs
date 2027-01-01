//! The run tables of the state database: the one place run state is read and written.

use super::cold;
use super::import::ensure_imported;
use super::overall_status;
use crate::clock::{Clock, SystemClock};
use crate::models::constants::messages::FAILED_TO_READ_RUN_STATE;
use crate::models::constants::run_cold::{
    NO_REQUEST, RUNS_WITH_COLD, RUN_FULL_COLUMNS, RUN_SUMMARY_COLUMNS, SELECT_RUN_DATA_COLD,
    SELECT_RUN_DATA_NATIVE_COLD, UPSERT_RUN_COLD,
};
use crate::models::constants::run_sql::*;
use crate::models::enums::run_error::RunError;
use crate::models::enums::run_mode::RunMode;
use crate::models::run_journal_entry::RunJournalEntry;
use crate::models::run_record::{NativeColumns, RunFilter, RunRecord};
use crate::models::run_split::RunSplit;
use crate::models::run_state::{RunState, StageState};
use crate::models::run_summary::RunSummary;
use aidp_state::db::StateDb;
use aidp_util::time::millis_of;
use rusqlite::types::Value;
use rusqlite::{params, Connection, OptionalExtension, Row, Transaction};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;

/// The database serving a run: the one bound to its vault, else to its workspace (a legacy
/// `.aidp/pipelines` run), else the default state database of the process. Imports the run
/// tree of the vault or workspace into it the first time.
pub fn database_for(
    vault_root: Option<&Path>,
    workspace_root: &Path,
) -> anyhow::Result<Arc<StateDb>> {
    let anchor = vault_root.unwrap_or(workspace_root);
    let (database, _) = aidp_state::vault_binding::resolve_for_vault(anchor)?;
    ensure_imported(&database, vault_root, workspace_root);
    Ok(database)
}

fn now_ms() -> i64 {
    SystemClock.now_ms()
}

fn path_text(path: &Path) -> String {
    aidp_util::paths::plain_path_str(&path.to_string_lossy())
}

fn plain_columns(state: &RunState) -> (String, bool) {
    let status = overall_status(state);
    (status.skill_word().to_string(), status.is_terminal())
}

/// Replaces the whole row of `state`, creating it when absent. Only for a run no other writer can
/// know yet, the import and tests; a change to an existing run goes through [`update`].
pub fn save(state: &RunState) -> anyhow::Result<()> {
    let database = database_for(state.vault_root.as_deref(), &state.workspace_root)?;
    save_in(&database, state, None)
}

/// Inserts the row of a new run; a run that already has this id is a [`RunError::Conflict`]
/// and nothing is written. Every creation path uses this, never [`save`].
pub fn create(state: &RunState) -> anyhow::Result<()> {
    let database = database_for(state.vault_root.as_deref(), &state.workspace_root)?;
    create_in(&database, state, None)
}

/// [`create`] into `database`, with the native columns of a run that has a daemon view.
pub fn create_in(
    database: &StateDb,
    state: &RunState,
    native: Option<&NativeColumns>,
) -> anyhow::Result<()> {
    database.write(|transaction| {
        let taken = transaction
            .query_row(SELECT_NATIVE_STATUS, [&state.run_id], |_| Ok(()))
            .optional()?
            .is_some();
        if taken {
            return Err(anyhow::Error::new(RunError::Conflict(format!(
                "run {} already exists in the state database",
                state.run_id
            ))));
        }
        write_run(transaction, state, native)
    })
}

/// [`save`] into `database`; a run holding a native view keeps its status columns unless `native`
/// replaces them.
pub fn save_in(
    database: &StateDb,
    state: &RunState,
    native: Option<&NativeColumns>,
) -> anyhow::Result<()> {
    database.write(|transaction| write_run(transaction, state, native))
}

/// [`save_in`] inside a transaction the caller owns.
pub fn write_run(
    transaction: &Transaction,
    state: &RunState,
    native: Option<&NativeColumns>,
) -> anyhow::Result<()> {
    write_run_row(transaction, state, native, now_ms())
}

/// [`write_run`] stamping the row `updated_at_ms` instead of now, as the import does.
pub fn write_run_at(
    transaction: &Transaction,
    state: &RunState,
    native: Option<&NativeColumns>,
    updated_at_ms: i64,
) -> anyhow::Result<()> {
    write_run_row(transaction, state, native, updated_at_ms)
}

fn run_not_found(run_id: &str) -> anyhow::Error {
    anyhow::Error::new(RunError::NotFound(format!(
        "{FAILED_TO_READ_RUN_STATE} {run_id}: no such run in the state database"
    )))
}

/// Reads run `run_id`, applies `apply` to the fresh state and writes it back in one IMMEDIATE
/// transaction, bumping `revision`; nothing is written when `apply` changed nothing. `apply` must
/// be pure and fast: no I/O, no subprocess, no call into this database.
pub fn update<T>(
    database: &StateDb,
    run_id: &str,
    apply: impl FnOnce(&mut RunState) -> anyhow::Result<T>,
) -> anyhow::Result<T> {
    update_with(database, run_id, apply).map(|(_, result)| result)
}

/// [`update`], also returning the state as committed.
pub fn update_with<T>(
    database: &StateDb,
    run_id: &str,
    apply: impl FnOnce(&mut RunState) -> anyhow::Result<T>,
) -> anyhow::Result<(RunState, T)> {
    database.write(|transaction| {
        let (stored, cold_state): (String, Option<String>) = transaction
            .query_row(SELECT_RUN_DATA_COLD, [run_id], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })
            .optional()?
            .ok_or_else(|| run_not_found(run_id))?;
        let mut state = cold::join_state(&stored, cold_state.as_deref())?;
        let result = apply(&mut state)?;
        let mut split = cold::split(&state, None)?;
        let same_cold = same_cold_state(&split, cold_state.as_deref());
        if same_cold {
            keep_stored_cold(&mut split, None, cold_state.as_deref());
        }
        if !same_json(&split.data, &stored) || !same_cold {
            write_split(transaction, &state, None, &split, now_ms())?;
        }
        Ok((state, result))
    })
}

/// [`update`] for a run with a daemon view: `apply` gets the fresh state and the fresh view JSON,
/// and returns the view columns to store. The state and the view commit together.
pub fn update_native<T>(
    database: &StateDb,
    run_id: &str,
    apply: impl FnOnce(&mut RunState, Option<&str>) -> anyhow::Result<(NativeColumns, T)>,
) -> anyhow::Result<(RunState, T)> {
    update_native_journaled(database, run_id, |state, native, _| apply(state, native))
}

/// [`update_native`] where `apply` may also push journal entries; they are appended in the same
/// transaction. The row is not written when neither the state nor the view JSON changed.
pub fn update_native_journaled<T>(
    database: &StateDb,
    run_id: &str,
    apply: impl FnOnce(
        &mut RunState,
        Option<&str>,
        &mut Vec<RunJournalEntry>,
    ) -> anyhow::Result<(NativeColumns, T)>,
) -> anyhow::Result<(RunState, T)> {
    database.write(|transaction| {
        let (stored, native, request, cold_state): (
            String,
            Option<String>,
            Option<String>,
            Option<String>,
        ) = transaction
            .query_row(SELECT_RUN_DATA_NATIVE_COLD, [run_id], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
            })
            .optional()?
            .ok_or_else(|| run_not_found(run_id))?;
        let mut state = cold::join_state(&stored, cold_state.as_deref())?;
        let joined = cold::join_native(native.clone(), request.as_deref());
        let mut journal = Vec::new();
        let (columns, result) = apply(&mut state, joined.as_deref(), &mut journal)?;
        let mut split = cold::split(&state, Some(&columns.json))?;
        let same_request = same_json(
            request.as_deref().unwrap_or(NO_REQUEST),
            split.request.as_deref().unwrap_or(NO_REQUEST),
        );
        let same_cold = same_cold_state(&split, cold_state.as_deref());
        if same_request && same_cold {
            keep_stored_cold(&mut split, request.as_deref(), cold_state.as_deref());
        }
        let unchanged = match (&native, &split.native) {
            (Some(stored_native), Some(next)) => same_json(stored_native, next),
            (stored_native, next) => stored_native == next,
        } && same_request
            && same_json(&split.data, &stored)
            && same_cold;
        if !unchanged {
            write_split(transaction, &state, Some(&columns), &split, now_ms())?;
        }
        write_journal(transaction, run_id, &journal)?;
        Ok((state, result))
    })
}

/// [`update_with`] for an in-memory `state`: applies `apply` to the fresh stored state and
/// replaces `*state` with what was committed.
pub fn update_state<T>(
    state: &mut RunState,
    apply: impl FnOnce(&mut RunState) -> anyhow::Result<T>,
) -> anyhow::Result<T> {
    let database = database_for(state.vault_root.as_deref(), &state.workspace_root)?;
    let (committed, result) = update_with(&database, &state.run_id.clone(), apply)?;
    *state = committed;
    Ok(result)
}

/// True when both texts hold the same JSON, whatever their key order or spacing.
fn same_json(left: &str, right: &str) -> bool {
    left == right
        || matches!(
            (
                serde_json::from_str::<serde_json::Value>(left),
                serde_json::from_str::<serde_json::Value>(right)
            ),
            (Ok(left), Ok(right)) if left == right
        )
}

/// Puts the stored cold texts back into `split` when they only differ by key order, so the cold upsert finds nothing to write.
fn keep_stored_cold(split: &mut RunSplit, request: Option<&str>, state: Option<&str>) {
    if let (Some(request), Some(_)) = (request, &split.request) {
        split.request = Some(request.to_string());
    }
    if let Some(state) = state {
        split.state = state.to_string();
    }
}

fn same_cold_state(split: &RunSplit, stored: Option<&str>) -> bool {
    cold::cold_state_value(Some(&split.state)) == cold::cold_state_value(stored)
}

fn write_run_row(
    transaction: &Transaction,
    state: &RunState,
    native: Option<&NativeColumns>,
    updated_at_ms: i64,
) -> anyhow::Result<()> {
    let split = cold::split(state, native.map(|columns| columns.json.as_str()))?;
    write_split(transaction, state, native, &split, updated_at_ms)
}

fn write_split(
    transaction: &Transaction,
    state: &RunState,
    native: Option<&NativeColumns>,
    split: &RunSplit,
    updated_at_ms: i64,
) -> anyhow::Result<()> {
    let existing = transaction
        .query_row(SELECT_NATIVE_STATUS, [&state.run_id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, bool>(1)?,
                row.get::<_, Option<i64>>(2)?,
                row.get::<_, bool>(3)?,
            ))
        })
        .optional()?;
    let (status, is_final, ended_at_ms, native_json) = match (native, existing) {
        (Some(columns), _) => (
            columns.status.clone(),
            columns.is_final,
            columns.ended_at.as_deref().and_then(millis_of),
            split.native.clone(),
        ),
        (None, Some((status, is_final, ended, true))) => (status, is_final, ended, None),
        (None, _) => {
            let (status, is_final) = plain_columns(state);
            (status, is_final, None, None)
        }
    };
    let ended_at_ms = if is_final {
        ended_at_ms.or_else(|| Some(now_ms()))
    } else {
        None
    };
    let (cost_usd, tokens_billable) = state.cost.as_ref().map_or((None, None), |cost| {
        (cost.total_usd, i64::try_from(cost.tokens_billable).ok())
    });
    let route_input = state
        .inputs
        .get(crate::models::constants::run_inputs::INPUT_ROUTE)
        .and_then(|value| value.as_str())
        .map(str::to_string);
    transaction.execute(
        UPSERT_RUN,
        params![
            state.run_id,
            state.pipeline_id,
            state.repo,
            state.feature,
            state.mode.as_ref().map(RunMode::as_str),
            route_input,
            path_text(&state.run_dir),
            path_text(&state.workspace_root),
            state.vault_root.as_deref().map(path_text),
            status,
            is_final,
            state.workflow_run_id,
            state.started_at,
            millis_of(&state.started_at).unwrap_or_else(now_ms),
            updated_at_ms,
            ended_at_ms,
            cost_usd,
            tokens_billable,
            split.data,
            native_json,
        ],
    )?;
    transaction.execute(
        UPSERT_RUN_COLD,
        params![state.run_id, split.request, split.state],
    )?;
    write_stage_rows(transaction, state)
}

fn stage_values(run_id: &str, position: usize, stage: &StageState) -> anyhow::Result<Vec<Value>> {
    let usage = stage.usage.as_ref();
    let count = |value: Option<u64>| value.and_then(|number| i64::try_from(number).ok());
    let text = |value: Option<String>| value.map_or(Value::Null, Value::Text);
    let number = |value: Option<i64>| value.map_or(Value::Null, Value::Integer);
    let name_of = |value: Option<Result<serde_json::Value, serde_json::Error>>| {
        text(
            value
                .and_then(Result::ok)
                .and_then(|json| json.as_str().map(str::to_string)),
        )
    };
    Ok(vec![
        Value::Text(run_id.to_string()),
        Value::Integer(i64::try_from(position)?),
        Value::Text(stage.name.clone()),
        Value::Text(
            serde_json::to_value(stage.status)?
                .as_str()
                .unwrap_or_default()
                .to_string(),
        ),
        text(stage.started_at.clone()),
        text(stage.finished_at.clone()),
        number(count(stage.duration_ms)),
        number(count(stage.tokens_used)),
        text(usage.and_then(|used| used.model.clone())),
        text(usage.and_then(|used| used.agent_type.clone())),
        name_of(usage.map(|used| serde_json::to_value(used.bucket))),
        name_of(usage.map(|used| serde_json::to_value(used.source))),
        Value::Integer(count(usage.map(|used| used.input)).unwrap_or(0)),
        Value::Integer(count(usage.map(|used| used.output)).unwrap_or(0)),
        Value::Integer(count(usage.map(|used| used.cache_creation)).unwrap_or(0)),
        Value::Integer(count(usage.map(|used| used.cache_read)).unwrap_or(0)),
        usage
            .and_then(|used| used.cost_usd)
            .map_or(Value::Null, Value::Real),
        text(usage.and_then(|used| used.pricing_version.clone())),
        number(usage.and_then(|used| used.tool_calls).map(i64::from)),
    ])
}

/// Brings the `run_stages` rows of the run to `state`, touching only the rows that changed.
fn write_stage_rows(transaction: &Transaction, state: &RunState) -> anyhow::Result<()> {
    let mut stored: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    let mut select = transaction.prepare_cached(SELECT_RUN_STAGE_ROWS)?;
    let rows = select.query_map([&state.run_id], |row| {
        (0..STAGE_COLUMNS)
            .map(|column| row.get::<_, Value>(column))
            .collect::<rusqlite::Result<Vec<Value>>>()
    })?;
    for row in rows {
        let values = row?;
        if let Value::Text(name) = &values[STAGE_NAME_COLUMN] {
            stored.insert(name.clone(), values);
        }
    }
    drop(select);
    let mut upsert = transaction.prepare_cached(UPSERT_RUN_STAGE)?;
    let mut kept = BTreeSet::new();
    for (position, stage) in state.stages.iter().enumerate() {
        let values = stage_values(&state.run_id, position, stage)?;
        if stored.get(&stage.name) != Some(&values) {
            upsert.execute(rusqlite::params_from_iter(values.iter()))?;
        }
        kept.insert(stage.name.as_str());
    }
    for name in stored.keys().filter(|name| !kept.contains(name.as_str())) {
        transaction.execute(DELETE_RUN_STAGE, params![state.run_id, name])?;
    }
    Ok(())
}

fn write_journal(
    transaction: &Transaction,
    run_id: &str,
    journal: &[RunJournalEntry],
) -> anyhow::Result<()> {
    for entry in journal {
        let (kind, slot, stride) = match entry.stage_row {
            None => (TRANSITION_KIND_RUN, 0, RUN_JOURNAL_STRIDE),
            Some(row) => (
                TRANSITION_KIND_STAGE,
                i64::try_from(row)?,
                STAGE_JOURNAL_STRIDE,
            ),
        };
        transaction.execute(
            INSERT_RUN_TRANSITION,
            params![
                kind,
                slot,
                stride,
                run_id,
                entry.event,
                entry.to_state,
                now_ms()
            ],
        )?;
    }
    Ok(())
}

type RunRecordParts = (
    String,
    Option<String>,
    String,
    bool,
    i64,
    i64,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    bool,
);

fn record_of(row: &Row) -> rusqlite::Result<RunRecordParts> {
    Ok((
        row.get(1)?,
        row.get(2)?,
        row.get(3)?,
        row.get(4)?,
        row.get(5)?,
        row.get(6)?,
        row.get(7)?,
        row.get(8)?,
        row.get(9)?,
        row.get(10)?,
        row.get(11)?,
    ))
}

fn build(parts: RunRecordParts) -> anyhow::Result<RunRecord> {
    let (
        data,
        native,
        status,
        is_final,
        revision,
        updated_at_ms,
        pixellab,
        balance,
        request,
        cold,
        detail_purged,
    ) = parts;
    Ok(RunRecord {
        state: cold::join_state(&data, cold.as_deref())?,
        native: cold::join_native(native, request.as_deref()),
        status,
        is_final,
        revision,
        updated_at_ms,
        pixellab,
        pixellab_balance: balance,
        detail_purged,
    })
}

/// The rows that decode; an unreadable one is left out of a listing and reported.
fn select_records(
    connection: &Connection,
    clause: &str,
    arguments: &[&dyn rusqlite::ToSql],
) -> anyhow::Result<Vec<RunRecord>> {
    let rows = decode_records(connection, clause, arguments)?;
    Ok(rows
        .into_iter()
        .filter_map(|row| {
            row.map_err(|error| tracing::warn!(%error, "a run is left out of the list"))
                .ok()
        })
        .collect())
}

/// The first matching row, an error when it is there but cannot be decoded.
fn select_one(
    connection: &Connection,
    clause: &str,
    arguments: &[&dyn rusqlite::ToSql],
) -> anyhow::Result<Option<RunRecord>> {
    let first = decode_records(connection, clause, arguments)?
        .into_iter()
        .next();
    Ok(first.transpose()?)
}

fn decode_records(
    connection: &Connection,
    clause: &str,
    arguments: &[&dyn rusqlite::ToSql],
) -> anyhow::Result<Vec<Result<RunRecord, RunError>>> {
    let sql = format!("SELECT {RUN_FULL_COLUMNS} FROM {RUNS_WITH_COLD} {clause}");
    let mut statement = connection.prepare_cached(&sql)?;
    let rows = statement.query_map(arguments, |row| {
        Ok((row.get::<_, String>(0)?, record_of(row)?))
    })?;
    let mut records = Vec::new();
    for row in rows {
        let (run_id, parts) = row?;
        records.push(build(parts).map_err(|error| RunError::Unreadable {
            run_id,
            cause: format!("{error:#}"),
        }));
    }
    Ok(records)
}

fn select_summaries(
    connection: &Connection,
    clause: &str,
    arguments: &[&dyn rusqlite::ToSql],
) -> anyhow::Result<Vec<RunSummary>> {
    let sql = format!("SELECT {RUN_SUMMARY_COLUMNS} FROM {RUNS_WITH_COLD} {clause}");
    let mut statement = connection.prepare_cached(&sql)?;
    let rows = statement.query_map(arguments, |row| {
        let request: Option<String> = row.get(14)?;
        Ok(RunSummary {
            run_id: row.get(0)?,
            pipeline_id: row.get(1)?,
            repo: row.get(2)?,
            feature: row.get(3)?,
            status: row.get(4)?,
            is_final: row.get(5)?,
            revision: row.get(6)?,
            updated_at_ms: row.get(7)?,
            started_at: row.get(8)?,
            ended_at_ms: row.get(9)?,
            cost_usd: row.get(10)?,
            tokens_billable: row.get(11)?,
            vault_root: row.get(12)?,
            native: cold::join_native(row.get(13)?, request.as_deref()),
            detail_purged: row.get(15)?,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

/// The run `run_id`, by primary key.
pub fn find(database: &StateDb, run_id: &str) -> anyhow::Result<Option<RunRecord>> {
    database.read(|connection| select_one(connection, "WHERE run_id = ?1", &[&run_id]))
}

/// The columns and daemon view of run `run_id`, without its state document.
pub fn find_summary(database: &StateDb, run_id: &str) -> anyhow::Result<Option<RunSummary>> {
    database.read(|connection| {
        Ok(
            select_summaries(connection, "WHERE run_id = ?1", &[&run_id])?
                .into_iter()
                .next(),
        )
    })
}

/// The run stored for `run_dir`, if any.
pub fn find_by_dir(database: &StateDb, run_dir: &Path) -> anyhow::Result<Option<RunRecord>> {
    let dir = path_text(run_dir);
    database.read(|connection| select_one(connection, "WHERE run_dir = ?1", &[&dir]))
}

/// The run whose Workflow tool run id is `workflow_run_id`, the newest when several match.
pub fn find_by_workflow_run_id(
    database: &StateDb,
    workflow_run_id: &str,
) -> anyhow::Result<Option<RunRecord>> {
    database.read(|connection| {
        select_one(
            connection,
            "WHERE workflow_run_id = ?1 ORDER BY started_at_ms DESC LIMIT 1",
            &[&workflow_run_id],
        )
    })
}

/// The newest daemon run started with `client_request_id`, read without decoding the others.
pub fn find_by_client_request_id(
    database: &StateDb,
    client_request_id: &str,
) -> anyhow::Result<Option<RunSummary>> {
    database.read(|connection| {
        Ok(select_summaries(
            connection,
            "WHERE native IS NOT NULL AND COALESCE(\
             CASE WHEN json_valid(c.request) THEN json_extract(c.request, '$.clientRequestId') END, \
             CASE WHEN json_valid(native) THEN json_extract(native, '$.request.clientRequestId') END\
             ) = ?1 ORDER BY started_at_ms DESC, run_id DESC LIMIT 1",
            &[&client_request_id],
        )?
        .into_iter()
        .next())
    })
}

/// The `revision` of the run stored for `run_dir`, one indexed query; `None` when absent.
pub fn revision_by_dir(database: &StateDb, run_dir: &Path) -> anyhow::Result<Option<i64>> {
    let dir = path_text(run_dir);
    database.read(|connection| {
        Ok(connection
            .query_row(
                "SELECT revision FROM runs WHERE run_dir = ?1",
                [&dir],
                |row| row.get(0),
            )
            .optional()?)
    })
}

/// Runs matching `filter`, newest first, each with its full state.
pub fn list(database: &StateDb, filter: &RunFilter) -> anyhow::Result<Vec<RunRecord>> {
    list_with(database, filter, select_records)
}

/// [`list`] reading the columns and the daemon view only, never the stored state document.
pub fn list_summaries(database: &StateDb, filter: &RunFilter) -> anyhow::Result<Vec<RunSummary>> {
    list_with(database, filter, select_summaries)
}

type SelectRows<T> = fn(&Connection, &str, &[&dyn rusqlite::ToSql]) -> anyhow::Result<Vec<T>>;

fn list_with<T>(
    database: &StateDb,
    filter: &RunFilter,
    select: SelectRows<T>,
) -> anyhow::Result<Vec<T>> {
    let mut clauses: Vec<&str> = Vec::new();
    let mut arguments: Vec<&dyn rusqlite::ToSql> = Vec::new();
    if let Some(repo) = &filter.repo {
        clauses.push("repo = ?");
        arguments.push(repo);
    }
    if let Some(feature) = &filter.feature {
        clauses.push("feature = ?");
        arguments.push(feature);
    }
    if let Some(run_dir) = &filter.run_dir {
        clauses.push("run_dir = ?");
        arguments.push(run_dir);
    }
    if let Some(workspace_root) = &filter.workspace_root {
        clauses.push("workspace_root = ?");
        arguments.push(workspace_root);
    }
    if let Some(mode) = &filter.mode {
        clauses.push("mode = ?");
        arguments.push(mode);
    }
    if filter.only_open {
        clauses.push("is_final = 0");
    }
    if filter.with_native {
        clauses.push("native IS NOT NULL");
    }
    let limit = filter.limit.map(|limit| limit as i64).unwrap_or(-1);
    arguments.push(&limit);
    let numbered: Vec<String> = clauses
        .iter()
        .enumerate()
        .map(|(index, clause)| clause.replace('?', &format!("?{}", index + 1)))
        .collect();
    let where_clause = if numbered.is_empty() {
        String::new()
    } else {
        format!("WHERE {} ", numbered.join(" AND "))
    };
    let clause = format!(
        "{where_clause}ORDER BY started_at_ms DESC, run_id DESC LIMIT ?{}",
        arguments.len()
    );
    database.read(|connection| select(connection, &clause, &arguments))
}

/// The daemon runs that are not final, and the final ones no listing reported yet (reported
/// here: they are marked, so the next call omits them). Newest first; a second value tells
/// which of the returned records were final.
pub fn list_unsettled(database: &StateDb) -> anyhow::Result<Vec<RunSummary>> {
    let clause = format!("WHERE {UNSETTLED_CLAUSE} ORDER BY started_at_ms DESC, run_id DESC");
    let peek = database.read(|connection| select_summaries(connection, &clause, &[]))?;
    if peek.iter().all(|record| !record.is_final) {
        return Ok(peek);
    }
    database.write(|transaction| {
        let records = select_summaries(transaction, &clause, &[])?;
        for record in records.iter().filter(|record| record.is_final) {
            transaction.execute(MARK_REPORTED, [&record.run_id])?;
        }
        Ok(records)
    })
}

/// The daemon runs of `repo` that ended at or after `since_ms`, newest first.
pub fn list_ended_since(
    database: &StateDb,
    repo: &str,
    since_ms: i64,
    limit: usize,
) -> anyhow::Result<Vec<RunSummary>> {
    database.read(|connection| {
        select_summaries(
            connection,
            "WHERE native IS NOT NULL AND repo = ?1 AND ended_at_ms >= ?2 ORDER BY ended_at_ms DESC LIMIT ?3",
            &[&repo, &since_ms, &(limit as i64)],
        )
    })
}

/// Every repo segment some run recorded, sorted.
pub fn repos(database: &StateDb) -> anyhow::Result<Vec<String>> {
    database.read(|connection| {
        let mut statement = connection.prepare_cached(
            "SELECT DISTINCT repo FROM runs WHERE repo IS NOT NULL ORDER BY repo",
        )?;
        let rows = statement.query_map([], |row| row.get::<_, String>(0))?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    })
}

/// The workspaces recorded by the newest runs of `repo`, newest first, without duplicates.
pub fn workspaces_of_repo(
    database: &StateDb,
    repo: &str,
    limit: usize,
) -> anyhow::Result<Vec<std::path::PathBuf>> {
    database.read(|connection| {
        let mut statement = connection.prepare_cached(
            "SELECT DISTINCT workspace_root FROM runs WHERE repo = ?1 ORDER BY started_at_ms DESC LIMIT ?2",
        )?;
        let rows = statement.query_map(params![repo, limit as i64], |row| {
            row.get::<_, String>(0)
        })?;
        Ok(rows
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .map(std::path::PathBuf::from)
            .collect())
    })
}

/// How many runs the database holds, optionally for one repo.
pub fn count(database: &StateDb, repo: Option<&str>) -> anyhow::Result<u64> {
    database.read(|connection| {
        let total: i64 = match repo {
            Some(repo) => connection.query_row(
                "SELECT COUNT(*) FROM runs WHERE repo = ?1",
                [repo],
                |row| row.get(0),
            )?,
            None => connection.query_row("SELECT COUNT(*) FROM runs", [], |row| row.get(0))?,
        };
        Ok(u64::try_from(total).unwrap_or(0))
    })
}

/// The `revision` of a run row, bumped by every save from any process; `None` when absent.
pub fn revision(database: &StateDb, run_id: &str) -> anyhow::Result<Option<i64>> {
    database.read(|connection| {
        Ok(connection
            .query_row(SELECT_REVISION, [run_id], |row| row.get(0))
            .optional()?)
    })
}

/// The id and directory of every run with no recorded Pixellab usage or balance.
pub fn pixellab_missing(database: &StateDb) -> anyhow::Result<Vec<(String, String)>> {
    database.read(|connection| {
        let mut statement = connection.prepare_cached(SELECT_PIXELLAB_MISSING)?;
        let rows = statement
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    })
}

/// Stores the Pixellab usage summary and balance (JSON) of a run.
pub fn record_pixellab(
    database: &StateDb,
    run_id: &str,
    usage: Option<&str>,
    balance: Option<&str>,
) -> anyhow::Result<()> {
    database.write(|transaction| {
        transaction.execute(SET_PIXELLAB, params![run_id, usage, balance])?;
        Ok(())
    })
}

/// Loads a run's persisted state through the database of its vault or workspace.
pub fn load_in(
    vault: Option<&crate::models::vault::Vault>,
    workspace_root: &Path,
    run_id: &str,
) -> anyhow::Result<RunState> {
    let database = database_for(vault.map(|vault| vault.root.as_path()), workspace_root)?;
    load_from(&database, run_id)
}

/// Loads run `run_id` from `database`; a [`RunError::NotFound`] when it holds none.
pub fn load_from(database: &StateDb, run_id: &str) -> anyhow::Result<RunState> {
    find(database, run_id)?
        .map(|record| record.state)
        .ok_or_else(|| {
            anyhow::Error::new(RunError::NotFound(format!(
                "{FAILED_TO_READ_RUN_STATE} {run_id}: no such run in the state database"
            )))
        })
}

/// The run directory recorded for `run_id`, else, when there is no such run, the legacy path
/// under the workspace. A state that cannot be read is an error.
pub fn run_dir_for_in(
    vault: Option<&crate::models::vault::Vault>,
    workspace_root: &Path,
    run_id: &str,
) -> anyhow::Result<std::path::PathBuf> {
    match load_in(vault, workspace_root, run_id) {
        Ok(state) => Ok(state.run_dir),
        Err(error) if matches!(error.downcast_ref(), Some(RunError::NotFound(_))) => {
            Ok(workspace_root
                .join(aidp_util::names::LEGACY_PIPELINES_DIR)
                .join(run_id))
        }
        Err(error) => Err(error),
    }
}

#[cfg(test)]
#[path = "../../tests/unit/run_db_tests.rs"]
mod tests;
