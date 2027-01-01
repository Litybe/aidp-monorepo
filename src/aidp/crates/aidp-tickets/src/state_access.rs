//! Finding and preparing the state database of a vault: binding lookup, vault check,
//! one-time import, hand-edited config files and the JSON documents kept in `meta`.
//!
//! Nothing is recorded for a vault path that is not an existing directory (the vault root, the
//! import marker), so a wrong or unset path never locks the database to an empty import. A vault
//! without a `TODO/` folder records no ticket marker either: once the folder was imported and
//! archived the marker exists already, and a vault that never had one costs one `stat` per process.

use crate::import;
use crate::models::constants::default_config::DEFAULT_CONFIG_YAML;
use crate::models::constants::sql::COUNT_IMPORTED_NOTES;
use crate::models::constants::state_keys::{
    IMPORT_KIND_TICKETS, LEGACY_TODO_DIR, META_JOURNAL_REPAIRED, META_NOTE_HASHES_RECOVERED,
    META_TICKETS_IMPORTED,
};
use crate::models::enums::ticket_error::TicketError;
use aidp_state::meta::{meta_get, meta_set};
use aidp_state::models::constants::plain_path::META_VAULT_ROOT;
use aidp_state::{db::StateDb, import_state};
use aidp_util::names::{CONFIG_YAML_FILE, ROUTING_FILE};
use aidp_util::sync::lock;
use anyhow::Context;
use rusqlite::Connection;
use serde::{de::DeserializeOwned, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Names the read that failed, keeping its cause.
pub(crate) fn read_failed(what: impl Into<String>) -> impl FnOnce(anyhow::Error) -> TicketError {
    let what = what.into();
    |source| TicketError::Read { what, source }
}

/// A database ready to serve one vault.
#[derive(Clone)]
pub struct VaultState {
    pub database: Arc<StateDb>,
    pub config_dir: Option<PathBuf>,
}

/// Resolves the database bound to `vault_root` (or the process default) and prepares it.
pub fn ready(vault_root: &Path) -> anyhow::Result<VaultState> {
    let (database, binding_root) = aidp_state::vault_binding::resolve_for_vault(vault_root)?;
    prepare(vault_root, &binding_root, database)
}

/// Prepares an already chosen database for `vault_root`.
pub fn prepare(
    vault_root: &Path,
    binding_root: &Path,
    database: Arc<StateDb>,
) -> anyhow::Result<VaultState> {
    let config_dir = database
        .file_path()
        .and_then(Path::parent)
        .map(Path::to_path_buf);
    let vault_root = aidp_util::paths::plain_path(vault_root);
    let vault_root = vault_root.as_path();
    let expected = aidp_util::paths::plain_path_str(&binding_root.display().to_string());
    let ready_key = format!("{}|{expected}", vault_root.display());
    if database.is_ready(&ready_key) {
        return finish(config_dir, database);
    }
    let imported = database.read(|connection| Ok(meta_get(connection, META_TICKETS_IMPORTED)?))?;
    let recorded = database.read(|connection| Ok(meta_get(connection, META_VAULT_ROOT)?))?;
    if let Some(existing) = recorded
        .as_ref()
        .filter(|existing| !aidp_util::paths::same_path(existing, &expected))
    {
        anyhow::bail!(
            "the state database {} serves the vault {existing}, not {expected}: if the vault moved, run `aidp state rebind --vault {expected}`; otherwise pass --state-dir (or set AIDP_GATEWAY_DIR) to a directory of its own for this vault",
            database
                .file_path()
                .map_or_else(|| "in memory".to_string(), |path| path.display().to_string())
        );
    }
    let needs_repair = imported.is_some()
        && import::journal_path(vault_root).is_file()
        && database
            .read(|connection| Ok(meta_get(connection, META_JOURNAL_REPAIRED)?))?
            .is_none();
    let needs_recovery = imported.is_some()
        && vault_root.join(LEGACY_TODO_DIR).is_dir()
        && database.read(|connection| Ok(hashes_missing(connection)?))?;
    let vault_exists = vault_root.is_dir();
    let needs_record = recorded.is_none() && vault_exists;
    let needs_import = imported.is_none()
        && vault_root.join(LEGACY_TODO_DIR).is_dir()
        && import_state::failure(&database, IMPORT_KIND_TICKETS)?.is_none();
    if needs_record || needs_import || needs_repair || needs_recovery {
        let outcome = database.write(|transaction| {
            if needs_record && meta_get(transaction, META_VAULT_ROOT)?.is_none() {
                meta_set(transaction, META_VAULT_ROOT, expected.as_str())?;
            }
            if needs_import && meta_get(transaction, META_TICKETS_IMPORTED)?.is_none() {
                import::run(transaction, vault_root, config_dir.as_deref())?;
            } else if needs_repair && meta_get(transaction, META_JOURNAL_REPAIRED)?.is_none() {
                import::repair_journal(transaction, vault_root)?;
            }
            if needs_recovery && hashes_missing(transaction)? {
                import::recover_hashes(transaction, vault_root)?;
            }
            Ok(())
        });
        if needs_import {
            settle_import(&database, vault_root, &outcome)?;
        }
        outcome?;
    }
    if vault_exists || recorded.is_some() {
        database.mark_ready(&ready_key);
    }
    finish(config_dir, database)
}

/// Whether the one-time hash recovery still has to run: no marker and no recorded hash.
fn hashes_missing(connection: &Connection) -> rusqlite::Result<bool> {
    if meta_get(connection, META_NOTE_HASHES_RECOVERED)?.is_some() {
        return Ok(false);
    }
    let recorded: i64 = connection.query_row(COUNT_IMPORTED_NOTES, [], |row| row.get(0))?;
    Ok(recorded == 0)
}

/// Counts a failed one-time ticket import and gives it up after the same failure in a row; a
/// pass that worked forgets the earlier failures.
fn settle_import(
    database: &StateDb,
    vault_root: &Path,
    outcome: &anyhow::Result<()>,
) -> anyhow::Result<()> {
    match outcome {
        Ok(()) => import_state::note_success(database, IMPORT_KIND_TICKETS),
        Err(error) => {
            let paths = [vault_root.join(LEGACY_TODO_DIR).display().to_string()];
            if import_state::note_failure(
                database,
                IMPORT_KIND_TICKETS,
                &format!("{error:#}"),
                &paths,
            )? {
                tracing::warn!("legacy ticket import given up: {error:#}");
            }
            Ok(())
        }
    }
}

fn finish(config_dir: Option<PathBuf>, database: Arc<StateDb>) -> anyhow::Result<VaultState> {
    if let Some(dir) = &config_dir {
        ensure_default_config(dir)?;
    }
    Ok(VaultState {
        database,
        config_dir,
    })
}

/// State directories whose `config.yaml` this process already checked.
static CONFIGURED: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());

fn ensure_default_config(dir: &Path) -> anyhow::Result<()> {
    let mut checked = lock(&CONFIGURED);
    if checked.iter().any(|known| known == dir) {
        return Ok(());
    }
    let file = dir.join(CONFIG_YAML_FILE);
    let missing = matches!(std::fs::metadata(&file), Err(error) if error.kind() == std::io::ErrorKind::NotFound);
    if missing {
        std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
        std::fs::write(&file, DEFAULT_CONFIG_YAML)
            .with_context(|| format!("writing {}", file.display()))?;
    }
    checked.push(dir.to_path_buf());
    Ok(())
}

/// `config.yaml` of the vault's state directory.
pub fn config_file(vault_root: &Path) -> anyhow::Result<PathBuf> {
    state_dir(vault_root).map(|dir| dir.join(CONFIG_YAML_FILE))
}

/// `routing.yaml` of the vault's state directory.
pub fn routing_file(vault_root: &Path) -> anyhow::Result<PathBuf> {
    state_dir(vault_root).map(|dir| dir.join(ROUTING_FILE))
}

/// The directory the vault's state database lives in, found without opening or creating anything:
/// the directory of the database bound to the vault, else the process default. The flag is true
/// when a bound database gave the answer, false for the default fallback.
pub fn state_dir_path(vault_root: &Path) -> anyhow::Result<(PathBuf, bool)> {
    let bound: Vec<(Arc<StateDb>, PathBuf)> = aidp_state::db::bound_databases()
        .into_iter()
        .filter_map(|database| {
            let dir = database.file_path()?.parent()?.to_path_buf();
            Some((database, dir))
        })
        .collect();
    if let Some((_, dir)) = bound.first() {
        if bound.iter().all(|(_, other)| other == dir) {
            return Ok((dir.clone(), true));
        }
    }
    let vault = aidp_state::vault_binding::normalize(vault_root);
    let owner = bound
        .iter()
        .filter_map(|(database, dir)| {
            let recorded = database
                .read(|connection| Ok(meta_get(connection, META_VAULT_ROOT)?))
                .ok()??;
            let root = aidp_state::vault_binding::normalize(Path::new(&recorded));
            vault
                .starts_with(&root)
                .then(|| (root.components().count(), dir.clone()))
        })
        .max_by_key(|(depth, _)| *depth);
    match owner {
        Some((_, dir)) => Ok((dir, true)),
        None => aidp_state::paths::default_state_dir().map(|dir| (dir, false)),
    }
}

/// The directory of the vault's state database: config files, `dispatcher.json`, launch inputs.
pub fn state_dir(vault_root: &Path) -> anyhow::Result<PathBuf> {
    ready(vault_root)?
        .config_dir
        .context("this state database has no directory for config files")
}

/// Loads the JSON document kept under `key`; absent or invalid yields `None`, an unreadable
/// database is an error.
pub fn load_document<T: DeserializeOwned>(
    vault_root: &Path,
    key: &str,
) -> Result<Option<T>, TicketError> {
    let text = ready(vault_root)
        .and_then(|state| {
            state
                .database
                .read(|connection| Ok(meta_get(connection, key)?))
        })
        .map_err(read_failed(format!("reading state document {key}")))?;
    Ok(text.and_then(|text| {
        serde_json::from_str(&text)
            .map_err(|error| {
                tracing::warn!("invalid state document {key}: {error}; using defaults");
            })
            .ok()
    }))
}

/// Changes the document of `key` in one write transaction; a stored one that does not read is left
/// untouched and returned as an error.
pub fn update_document<T: DeserializeOwned + Serialize + Default>(
    vault_root: &Path,
    key: &str,
    change: impl FnOnce(&mut T),
) -> anyhow::Result<()> {
    ready(vault_root)?.database.write(|transaction| {
        let mut document = match meta_get(transaction, key)? {
            Some(text) => serde_json::from_str::<T>(&text)
                .with_context(|| format!("invalid state document {key}"))?,
            None => T::default(),
        };
        change(&mut document);
        let text = serde_json::to_string_pretty(&document)?;
        Ok(meta_set(transaction, key, &text)?)
    })
}

/// Stores `document` as JSON under `key`.
pub fn save_document<T: Serialize>(
    vault_root: &Path,
    key: &str,
    document: &T,
) -> anyhow::Result<()> {
    let text = serde_json::to_string_pretty(document)?;
    ready(vault_root)?
        .database
        .write(|transaction| Ok(meta_set(transaction, key, &text)?))
}
