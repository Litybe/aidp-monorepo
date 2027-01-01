//! Pixellab usage, read from the `pixellab-usage.json` files the art stages write in their stage
//! directory: generations and credits per run and per ticket, and the last known balance.
//! The daemon never calls Pixellab: it only reads what the stages recorded.

use crate::models::constants::pixellab::{
    BALANCE_KEYS, BALANCE_MAX_DEPTH, GENERATIONS_REMAINING_LABEL, MAX_RUNS_PER_TICKET,
    MAX_STAGE_DEPTH, META_PIXELLAB_BACKFILLED, USAGE_FILE,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};

/// One `pixellab-usage.json`, as the art stages write it.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PixellabUsageFile {
    #[serde(default)]
    pub balance_before: Option<Value>,
    #[serde(default)]
    pub balance_after: Option<Value>,
    /// Generations the stage spent; stages write fractions (`10.1`), rounded to whole ones here.
    #[serde(default, deserialize_with = "whole_generations")]
    pub generations: u32,
    /// One entry per job: a bare id, or an object (`id`, `tool`, `status`, `generations`, `note`).
    #[serde(default)]
    pub jobs: Vec<Value>,
    #[serde(default)]
    pub recorded_at: Option<String>,
}

fn whole_generations<'de, D>(deserializer: D) -> Result<u32, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let amount = Option::<f64>::deserialize(deserializer)?.unwrap_or(0.0);
    Ok(if amount.is_finite() && amount > 0.0 {
        amount.round().min(f64::from(u32::MAX)) as u32
    } else {
        0
    })
}

/// What the art stages of one run used.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RunPixellabUsage {
    pub run_id: String,
    pub generations: u32,
    pub jobs: u32,
    pub balance_before: Option<f64>,
    pub balance_after: Option<f64>,
    pub spent: Option<f64>,
    pub recorded_at: Option<String>,
    pub stages: u32,
}

/// What the runs of one ticket used.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TicketPixellabUsage {
    pub key: String,
    pub generations: u32,
    pub spent: f64,
    pub runs: Vec<RunPixellabUsage>,
}

/// The last balance an art stage recorded.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BalanceSnapshot {
    pub amount: Option<f64>,
    pub raw: Value,
    pub recorded_at: String,
    pub run_id: String,
}

/// The number following `label` in a text balance (`generations_remaining: 1436.60`).
fn labelled_number(text: &str, label: &str) -> Option<f64> {
    let start = text.to_ascii_lowercase().find(label)? + label.len();
    number_in(&text[start..])
}

/// A text balance as `get_balance` answers it: `credits: $0.00; generations_remaining: 1436.60; ...`.
/// A subscription spends its generations first, so they count while any remain; the first
/// number (the pay-as-you-go credits) only stands in when there are none.
fn text_balance(text: &str) -> Option<f64> {
    match labelled_number(text, GENERATIONS_REMAINING_LABEL) {
        Some(left) if left > 0.0 => Some(left),
        left => number_in(text).or(left),
    }
}

fn number_in(text: &str) -> Option<f64> {
    let start = text.find(|c: char| c.is_ascii_digit())?;
    let tail = &text[start..];
    let end = tail
        .find(|c: char| !(c.is_ascii_digit() || c == '.'))
        .unwrap_or(tail.len());
    tail[..end].parse().ok()
}

fn amount_at(value: &Value, depth: usize) -> Option<f64> {
    match value {
        Value::Number(number) => number.as_f64(),
        Value::String(text) => text_balance(text),
        Value::Object(map) if depth < BALANCE_MAX_DEPTH => {
            for key in BALANCE_KEYS {
                let found = map
                    .iter()
                    .find(|(name, _)| name.eq_ignore_ascii_case(key))
                    .and_then(|(_, inner)| amount_at(inner, depth + 1));
                if found.is_some() {
                    return found;
                }
            }
            None
        }
        _ => None,
    }
}

/// The credit amount of a raw `get_balance` answer: a number, or the first of the usual keys
/// (`credits`, `balance`, `usd`, ...) holding one, or the first number of a text answer.
pub fn balance_amount(raw: &Value) -> Option<f64> {
    amount_at(raw, 0)
}

/// Reads one usage file; `None` when it is missing or not the expected JSON.
pub fn read_usage_file(path: &Path) -> Option<PixellabUsageFile> {
    serde_json::from_str(&aidp_util::text::read_text_file(path).ok()?).ok()
}

fn collect_files(dir: &Path, depth: usize, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() && depth < MAX_STAGE_DEPTH {
            collect_files(&path, depth + 1, found);
        } else if path.file_name().is_some_and(|name| name == USAGE_FILE) {
            found.push(path);
        }
    }
}

/// Every usage file under a run directory (one per art stage).
pub fn usage_files(run_dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    collect_files(run_dir, 0, &mut found);
    found.sort();
    found
}

/// What one read of the usage files of a run yields: its usage and the newest balance it recorded.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RunUsageSummary {
    pub usage: RunPixellabUsage,
    pub balance: Option<BalanceSnapshot>,
}

/// The newest balance (`balanceAfter`, else `balanceBefore`) of `files`, the first of equal dates.
fn newest_balance(run_id: &str, files: &[PixellabUsageFile]) -> Option<BalanceSnapshot> {
    let mut best: Option<BalanceSnapshot> = None;
    for file in files {
        let Some(raw) = file
            .balance_after
            .clone()
            .or_else(|| file.balance_before.clone())
        else {
            continue;
        };
        let recorded_at = file.recorded_at.clone().unwrap_or_default();
        if best.as_ref().is_some_and(|b| b.recorded_at >= recorded_at) {
            continue;
        }
        best = Some(BalanceSnapshot {
            amount: balance_amount(&raw),
            raw,
            recorded_at,
            run_id: run_id.to_string(),
        });
    }
    best
}

/// The usage and the newest balance of one run, from a single read of its usage files.
pub fn summarize_run(run_id: &str, run_dir: &Path) -> RunUsageSummary {
    let mut files: Vec<PixellabUsageFile> = usage_files(run_dir)
        .iter()
        .filter_map(|path| read_usage_file(path))
        .collect();
    let balance = newest_balance(run_id, &files);
    files.sort_by(|a, b| a.recorded_at.cmp(&b.recorded_at));
    let before = files
        .iter()
        .find_map(|file| file.balance_before.as_ref().and_then(balance_amount));
    let after = files
        .iter()
        .rev()
        .find_map(|file| file.balance_after.as_ref().and_then(balance_amount));
    let usage = RunPixellabUsage {
        run_id: run_id.to_string(),
        generations: files.iter().map(|file| file.generations).sum(),
        jobs: files.iter().map(|file| file.jobs.len() as u32).sum(),
        balance_before: before,
        balance_after: after,
        spent: before.zip(after).map(|(before, after)| before - after),
        recorded_at: files.last().and_then(|file| file.recorded_at.clone()),
        stages: files.len() as u32,
    };
    RunUsageSummary { usage, balance }
}

/// The usage of one run: generations summed over its stages, balance from the first
/// `balanceBefore` to the last `balanceAfter`.
pub fn aggregate_run(run_id: &str, run_dir: &Path) -> RunPixellabUsage {
    summarize_run(run_id, run_dir).usage
}

/// The usage of a ticket from the usage of its runs, newest run first.
pub fn ticket_usage_of(
    key: &str,
    runs: impl Iterator<Item = RunPixellabUsage>,
) -> TicketPixellabUsage {
    let runs: Vec<RunPixellabUsage> = runs
        .take(MAX_RUNS_PER_TICKET)
        .filter(|run| run.stages > 0)
        .collect();
    TicketPixellabUsage {
        key: key.to_string(),
        generations: runs.iter().map(|run| run.generations).sum(),
        spent: runs.iter().filter_map(|run| run.spent).sum(),
        runs,
    }
}

/// The usage of ticket `key` as recorded on its runs in the state database.
pub fn aggregate_ticket(vault: &Path, key: &str) -> TicketPixellabUsage {
    crate::run_costs::RunCosts::open(vault).pixellab_of(key)
}

/// Records the Pixellab usage found in the stage directories of `state` on its run row, so no
/// later read walks the run directory. Call when a stage ends and when a run ends.
pub fn record_run(state: &aidp_core::models::run_state::RunState) {
    let summary = summarize_run(&state.run_id, &state.run_dir);
    if summary.usage.stages == 0 && summary.balance.is_none() {
        return;
    }
    let anchor = &state.run_dir;
    let Ok((database, _)) = aidp_state::resolve_for_vault(anchor) else {
        return;
    };
    let usage = serde_json::to_string(&summary.usage).ok();
    let balance = summary
        .balance
        .as_ref()
        .and_then(|snapshot| serde_json::to_string(snapshot).ok());
    if let Err(error) = aidp_core::run::record_pixellab(
        &database,
        &state.run_id,
        usage.as_deref(),
        balance.as_deref(),
    ) {
        tracing::warn!(%error, run = %state.run_id, "pixellab usage not recorded");
    }
}

/// Reads the usage files of every run that has no recorded Pixellab usage, once per database
/// (marker in `meta`), and stores what they hold. Returns how many runs received a summary.
pub fn backfill_runs(database: &aidp_state::StateDb) -> anyhow::Result<usize> {
    use rusqlite::OptionalExtension;
    let done = database.read(|connection| {
        Ok(connection
            .query_row(
                "SELECT value FROM meta WHERE key = ?1",
                [META_PIXELLAB_BACKFILLED],
                |row| row.get::<_, String>(0),
            )
            .optional()?
            .is_some())
    })?;
    if done {
        return Ok(0);
    }
    let mut filled = 0;
    for (run_id, run_dir) in aidp_core::run::pixellab_missing(database)? {
        let summary = summarize_run(&run_id, Path::new(&run_dir));
        if summary.usage.stages == 0 && summary.balance.is_none() {
            continue;
        }
        let usage = serde_json::to_string(&summary.usage).ok();
        let balance = summary
            .balance
            .as_ref()
            .and_then(|snapshot| serde_json::to_string(snapshot).ok());
        aidp_core::run::record_pixellab(database, &run_id, usage.as_deref(), balance.as_deref())?;
        filled += 1;
    }
    database.write(|transaction| {
        transaction.execute(
            "INSERT OR REPLACE INTO meta (key, value) VALUES (?1, ?2)",
            [
                META_PIXELLAB_BACKFILLED,
                &aidp_util::time::iso_millis(chrono::Utc::now()),
            ],
        )?;
        Ok(())
    })?;
    Ok(filled)
}

/// The newest of `candidates` by date, the first of equal dates.
pub fn newest_of(candidates: impl Iterator<Item = BalanceSnapshot>) -> Option<BalanceSnapshot> {
    let mut best: Option<BalanceSnapshot> = None;
    for candidate in candidates {
        if best
            .as_ref()
            .is_some_and(|b| b.recorded_at >= candidate.recorded_at)
        {
            continue;
        }
        best = Some(candidate);
    }
    best
}

/// The newest balance any run recorded.
pub fn latest_balance(vault: &Path) -> Option<BalanceSnapshot> {
    crate::run_costs::RunCosts::open(vault).latest_balance()
}

/// `GET /api/pixellab/balance`: the last known balance, its date and the configured reserve.
/// `balance` is `null` until an art stage has recorded one; the daemon never asks Pixellab itself.
pub fn balance_report(vault: &Path) -> Value {
    let reserve = if vault.as_os_str().is_empty() {
        0.0
    } else {
        aidp_tickets::config::load(vault)
            .budget
            .pixellab
            .min_reserve
    };
    let snapshot = (!vault.as_os_str().is_empty())
        .then(|| latest_balance(vault))
        .flatten();
    match snapshot {
        Some(found) => serde_json::json!({
            "balance": found.amount,
            "raw": found.raw,
            "recordedAt": found.recorded_at,
            "runId": found.run_id,
            "minReserve": reserve,
            "belowReserve": found.amount.is_some_and(|amount| reserve > 0.0 && amount < reserve),
        }),
        None => serde_json::json!({
            "balance": null,
            "raw": null,
            "recordedAt": null,
            "runId": null,
            "minReserve": reserve,
            "belowReserve": false,
        }),
    }
}

#[cfg(test)]
#[path = "../tests/unit/pixellab_usage_tests.rs"]
mod tests;
