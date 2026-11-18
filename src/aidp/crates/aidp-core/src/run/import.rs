//! One-time import of the legacy run files (`run-state.json`, `native-run.json`) into the
//! state database. Never deletes or modifies a legacy file.

use super::db::write_run_at;
use super::RunState;
use crate::clock::{Clock, SystemClock};
use crate::models::constants::run_sql::*;
use crate::models::run_import_progress::RunImportProgress;
use crate::models::run_import_report::{RunImportFailure, RunImportReport};
use crate::models::run_record::NativeColumns;
use aidp_state::{import_state, StateDb};
use rusqlite::OptionalExtension;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

/// Runs read and written per transaction by the import.
pub(super) const RUN_IMPORT_BATCH: usize = 50;
const NATIVE_FINAL_STATUSES: [&str; 3] = ["done", "failed", "cancelled"];

static DONE: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();

fn done_keys() -> std::sync::MutexGuard<'static, HashSet<String>> {
    DONE.get_or_init(|| Mutex::new(HashSet::new()))
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Imports the run trees of the vault and of the workspace once per database; failures are
/// logged and never stop the caller.
pub(super) fn ensure_imported(
    database: &StateDb,
    vault_root: Option<&Path>,
    workspace_root: &Path,
) {
    let mut trees = Vec::new();
    if let Some(vault) = vault_root {
        trees.push(vault.join(crate::vault::PIPELINES_DIR));
    }
    trees.push(workspace_root.join(LEGACY_WORKSPACE_PIPELINES));
    for tree in trees {
        let key = format!(
            "{}|{}",
            database
                .file_path()
                .map(|path| path.display().to_string())
                .unwrap_or_default(),
            aidp_state::vault_binding::normalize(&tree).display()
        );
        if done_keys().contains(&key) {
            continue;
        }
        match import_tree(database, &tree) {
            Ok(_) => {
                done_keys().insert(key);
            }
            Err(error) => {
                tracing::warn!(%error, tree = %tree.display(), "legacy runs not imported");
            }
        }
    }
}

fn marker_of(tree: &Path) -> String {
    format!(
        "{META_RUNS_IMPORTED_PREFIX}{}",
        aidp_state::vault_binding::normalize(tree).display()
    )
}

/// Imports every run below `tree` unless the database already did; `None` when it had.
pub fn import_tree(database: &StateDb, tree: &Path) -> anyhow::Result<Option<RunImportReport>> {
    import_tree_in_batches(database, tree, RUN_IMPORT_BATCH, None)
}

/// [`import_tree`] reading and writing `batch_size` runs per transaction. The marker is written
/// by the last batch only, so an import that stops early (a crash, or `stop_after` batches) is
/// resumed by the next call: a run already stored is skipped, never written twice, and the
/// stored report adds up every pass. A run that cannot be read or written is counted and
/// skipped, never failing its batch; an import that fails the same way
/// [`FAILURE_LIMIT`](aidp_state::models::constants::import_state::FAILURE_LIMIT) times in a row is
/// given up until `aidp state import --retry`.
pub(super) fn import_tree_in_batches(
    database: &StateDb,
    tree: &Path,
    batch_size: usize,
    stop_after: Option<usize>,
) -> anyhow::Result<Option<RunImportReport>> {
    if !tree.is_dir() {
        return Ok(None);
    }
    let marker = marker_of(tree);
    if marker_present(database, &marker)? {
        return Ok(None);
    }
    let kind = format!("{IMPORT_KIND_RUNS}{}", marker_suffix(&marker));
    if import_state::failure(database, &kind)?.is_some() {
        tracing::debug!(tree = %tree.display(), "the legacy run import was given up; `aidp state import --retry` retries it");
        return Ok(None);
    }
    match import_pass(database, tree, &marker, batch_size, stop_after) {
        Ok(report) => {
            import_state::note_success(database, &kind)?;
            Ok(report)
        }
        Err(error) => {
            let text = format!("{error:#}");
            if import_state::note_failure(database, &kind, &text, &[tree.display().to_string()])? {
                tracing::warn!(tree = %tree.display(), "legacy run import given up: {text}");
            }
            Err(error)
        }
    }
}

fn progress_key(marker: &str) -> String {
    format!("{META_RUNS_PROGRESS_PREFIX}{}", marker_suffix(marker))
}

fn read_progress(database: &StateDb, key: &str) -> anyhow::Result<RunImportProgress> {
    let text = database.read(|connection| {
        Ok(connection
            .query_row("SELECT value FROM meta WHERE key = ?1", [key], |row| {
                row.get::<_, String>(0)
            })
            .optional()?)
    })?;
    Ok(text
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default())
}

fn import_pass(
    database: &StateDb,
    tree: &Path,
    marker: &str,
    batch_size: usize,
    stop_after: Option<usize>,
) -> anyhow::Result<Option<RunImportReport>> {
    let progress_key = progress_key(marker);
    let progress = read_progress(database, &progress_key)?;
    let mut report = progress.report;
    report.tree = tree.display().to_string();
    let through = progress.through;
    let current_vault = vault_of_tree(tree);
    let mut found = Vec::new();
    collect_run_dirs(tree, 0, &mut found);
    let now_ms = SystemClock.now_ms();
    for (index, batch) in found.chunks(batch_size.max(1)).enumerate() {
        if stop_after.is_some_and(|limit| index >= limit) {
            return Ok(None);
        }
        let mut parsed = Vec::new();
        for run_dir in batch {
            let counted = !through.is_empty() && run_dir.display().to_string() <= through;
            match read_run(run_dir, current_vault) {
                Ok(entry) => parsed.push((counted, run_dir.clone(), entry)),
                Err(error) => note_unreadable(
                    &mut report,
                    run_dir.join(LEGACY_RUN_STATE_FILE).display().to_string(),
                    format!("{error:#}"),
                ),
            }
        }
        let last_dir = batch.last().map(|dir| dir.display().to_string());
        database.write(|transaction| {
            for (counted, run_dir, (state, native, updated_at_ms, documents)) in &parsed {
                let present: i64 =
                    transaction.query_row(RUN_EXISTS, [&state.run_id], |row| row.get(0))?;
                if present > 0 {
                    if !counted {
                        report.already_present += 1;
                    }
                    continue;
                }
                let written = import_state::guarded(transaction, || {
                    write_run_at(transaction, state, native.as_ref(), *updated_at_ms)?;
                    for (name, text) in documents {
                        transaction.execute(
                            RECORD_LEGACY_DOCUMENT,
                            rusqlite::params![LEGACY_KIND_RUN, state.run_id, name, text, now_ms],
                        )?;
                    }
                    transaction.execute(MARK_SETTLED_SEEN, [&state.run_id])?;
                    Ok(())
                })?;
                match written {
                    Ok(()) => {
                        report.runs += 1;
                        report.with_native_view += usize::from(native.is_some());
                    }
                    Err(error) => note_unreadable(
                        &mut report,
                        run_dir.join(LEGACY_RUN_STATE_FILE).display().to_string(),
                        error,
                    ),
                }
            }
            if let Some(last) = &last_dir {
                let saved = RunImportProgress {
                    report: report.clone(),
                    through: last.clone(),
                };
                transaction.execute(
                    "INSERT OR REPLACE INTO meta (key, value) VALUES (?1, ?2)",
                    [&progress_key, &serde_json::to_string(&saved)?],
                )?;
            }
            Ok(())
        })?;
    }
    database.write(|transaction| {
        let marked: Option<String> = transaction
            .query_row("SELECT value FROM meta WHERE key = ?1", [marker], |row| {
                row.get(0)
            })
            .optional()?;
        if marked.is_some() {
            return Ok(());
        }
        transaction.execute(
            "INSERT OR REPLACE INTO meta (key, value) VALUES (?1, ?2)",
            [marker, &SystemClock.now_rfc3339()],
        )?;
        transaction.execute(
            "INSERT OR REPLACE INTO meta (key, value) VALUES (?1, ?2)",
            [
                format!("{META_RUNS_REPORT_PREFIX}{}", marker_suffix(marker)),
                serde_json::to_string(&report)?,
            ],
        )?;
        transaction.execute("DELETE FROM meta WHERE key = ?1", [&progress_key])?;
        Ok(())
    })?;
    if report.runs > 0 || !report.unreadable.is_empty() {
        tracing::info!(
            "imported {} legacy run(s) from {} ({} unreadable)",
            report.runs,
            tree.display(),
            report.unreadable.len()
        );
    }
    Ok(Some(report))
}

/// Adds a failure to the report unless an earlier pass already listed that path.
fn note_unreadable(report: &mut RunImportReport, path: String, error: String) {
    if report.unreadable.iter().all(|known| known.path != path) {
        report.unreadable.push(RunImportFailure { path, error });
    }
}

fn marker_present(database: &StateDb, marker: &str) -> anyhow::Result<bool> {
    database.read(|connection| {
        Ok(connection
            .query_row("SELECT value FROM meta WHERE key = ?1", [marker], |row| {
                row.get::<_, String>(0)
            })
            .optional()?
            .is_some())
    })
}

fn marker_suffix(marker: &str) -> &str {
    marker
        .strip_prefix(META_RUNS_IMPORTED_PREFIX)
        .unwrap_or(marker)
}

/// The report stored for `tree`, when it was imported.
pub fn import_report(database: &StateDb, tree: &Path) -> anyhow::Result<Option<RunImportReport>> {
    let key = format!(
        "{META_RUNS_REPORT_PREFIX}{}",
        marker_suffix(&marker_of(tree))
    );
    let text = database.read(|connection| {
        Ok(connection
            .query_row("SELECT value FROM meta WHERE key = ?1", [&key], |row| {
                row.get::<_, String>(0)
            })
            .optional()?)
    })?;
    Ok(text.and_then(|text| serde_json::from_str(&text).ok()))
}

fn collect_run_dirs(dir: &Path, depth: usize, found: &mut Vec<PathBuf>) {
    if dir.join(LEGACY_RUN_STATE_FILE).is_file() {
        found.push(dir.to_path_buf());
        return;
    }
    if depth >= IMPORT_MAX_DEPTH {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut children: Vec<PathBuf> = entries
        .flatten()
        .filter(|entry| {
            entry.path().is_dir() && !entry.file_name().to_string_lossy().starts_with('.')
        })
        .map(|entry| entry.path())
        .collect();
    children.sort();
    for child in children {
        collect_run_dirs(&child, depth + 1, found);
    }
}

type Imported = (RunState, Option<NativeColumns>, i64, Vec<(String, String)>);

fn read_run(run_dir: &Path, current_vault: Option<&Path>) -> anyhow::Result<Imported> {
    let state_path = run_dir.join(LEGACY_RUN_STATE_FILE);
    let text = crate::text::read_text_lenient(&state_path)?;
    let mut state: RunState = serde_json::from_str(&text)?;
    use_plain_paths(&mut state);
    rebase_onto_vault(&mut state, current_vault);
    let updated_at_ms = std::fs::metadata(&state_path)
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .and_then(|elapsed| i64::try_from(elapsed.as_millis()).ok())
        .unwrap_or_default();
    let native_text = std::fs::read_to_string(run_dir.join(LEGACY_NATIVE_RUN_FILE)).ok();
    let native = native_text.as_deref().and_then(native_columns);
    let mut documents = vec![(LEGACY_RUN_STATE_FILE.to_string(), text)];
    if let Some(raw) = native_text {
        documents.push((LEGACY_NATIVE_RUN_FILE.to_string(), raw));
    }
    Ok((state, native, updated_at_ms, documents))
}

/// Rewrites every path of a legacy state in its plain form, never `\\?\...`.
fn use_plain_paths(state: &mut RunState) {
    let plain = |path: &mut PathBuf| *path = aidp_state::plain_path(path);
    plain(&mut state.pipeline_path);
    plain(&mut state.workspace_root);
    plain(&mut state.run_dir);
    state.vault_root.iter_mut().for_each(plain);
    state.knowledge_root.iter_mut().for_each(plain);
    for stage in &mut state.stages {
        plain(&mut stage.stage_dir);
        stage.outputs.values_mut().for_each(plain);
    }
}

/// The vault a `Pipelines` tree belongs to; `None` for any other tree.
fn vault_of_tree(tree: &Path) -> Option<&Path> {
    (tree.file_name() == Some(std::ffi::OsStr::new(crate::vault::PIPELINES_DIR)))
        .then(|| tree.parent())
        .flatten()
}

/// Moves every path stored under the vault root the notes were written in onto the current vault
/// root, when the two differ.
fn rebase_onto_vault(state: &mut RunState, current_vault: Option<&Path>) {
    let (Some(current), Some(old)) = (current_vault, state.vault_root.clone()) else {
        return;
    };
    let current = aidp_state::plain_path(current).display().to_string();
    let old = old.display().to_string();
    if aidp_state::same_path(&old, &current) {
        return;
    }
    let current_trimmed = aidp_state::plain_path::trim_separators(&current);
    let rebase = |path: &mut PathBuf| {
        let text = path.display().to_string();
        if let Some(rest) = aidp_state::plain_path::path_under(&text, &old) {
            *path = PathBuf::from(format!("{current_trimmed}{rest}"));
        }
    };
    rebase(&mut state.pipeline_path);
    rebase(&mut state.workspace_root);
    rebase(&mut state.run_dir);
    state.vault_root.iter_mut().for_each(rebase);
    state.knowledge_root.iter_mut().for_each(rebase);
    for stage in &mut state.stages {
        rebase(&mut stage.stage_dir);
        stage.outputs.values_mut().for_each(rebase);
    }
}

fn native_columns(raw: &str) -> Option<NativeColumns> {
    let value: serde_json::Value = serde_json::from_str(raw).ok()?;
    let status = value.get("status")?.as_str()?.to_string();
    Some(NativeColumns {
        is_final: NATIVE_FINAL_STATUSES.contains(&status.as_str()),
        ended_at: value
            .get("endedAt")
            .and_then(|ended| ended.as_str())
            .map(str::to_string),
        status,
        json: raw.to_string(),
    })
}
