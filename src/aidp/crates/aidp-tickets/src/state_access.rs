//! Finding and preparing the state database of a vault: binding lookup, vault check,
//! one-time import, hand-edited config files and the JSON documents kept in `meta`.

use crate::config;
use crate::import;
use crate::models::constants::sql::{SELECT_META, UPSERT_META};
use crate::models::constants::state_keys::{
    CONFIG_FILE, META_TICKETS_IMPORTED, META_VAULT_ROOT, ROUTING_FILE,
};
use aidp_state::StateDb;
use anyhow::Context;
use rusqlite::{Connection, OptionalExtension};
use serde::{de::DeserializeOwned, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// A database ready to serve one vault.
#[derive(Clone)]
pub struct VaultState {
    pub database: Arc<StateDb>,
    pub config_dir: Option<PathBuf>,
}

/// Resolves the database bound to `vault_root` (or the process default) and prepares it.
pub fn ready(vault_root: &Path) -> anyhow::Result<VaultState> {
    let (database, binding_root) = aidp_state::resolve_for_vault(vault_root)?;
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
    let expected = binding_root.display().to_string();
    let ready_key = format!("{}|{expected}", vault_root.display());
    if database.is_ready(&ready_key) {
        return finish(config_dir, database);
    }
    let imported = database.read(|connection| Ok(meta_get(connection, META_TICKETS_IMPORTED)?))?;
    let recorded = database.read(|connection| Ok(meta_get(connection, META_VAULT_ROOT)?))?;
    match recorded {
        Some(existing) if existing != expected => anyhow::bail!(
            "the state database {} serves the vault {existing}, not {expected}: pass --state-dir (or set AIDP_GATEWAY_DIR) to a directory of its own for this vault",
            database
                .file_path()
                .map_or_else(|| "in memory".to_string(), |path| path.display().to_string())
        ),
        _ => {}
    }
    if imported.is_none() || recorded.is_none() {
        database.write(|transaction| {
            if meta_get(transaction, META_VAULT_ROOT)?.is_none() {
                transaction.execute(UPSERT_META, [META_VAULT_ROOT, expected.as_str()])?;
            }
            if meta_get(transaction, META_TICKETS_IMPORTED)?.is_none() {
                import::run(transaction, vault_root, config_dir.as_deref())?;
            }
            Ok(())
        })?;
    }
    database.mark_ready(&ready_key);
    finish(config_dir, database)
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

fn ensure_default_config(dir: &Path) -> anyhow::Result<()> {
    let file = dir.join(CONFIG_FILE);
    if std::fs::metadata(&file).is_err() {
        std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
        std::fs::write(&file, config::default_yaml())
            .with_context(|| format!("writing {}", file.display()))?;
    }
    Ok(())
}

/// `config.yaml` of the vault's state directory.
pub fn config_file(vault_root: &Path) -> anyhow::Result<PathBuf> {
    state_dir(vault_root).map(|dir| dir.join(CONFIG_FILE))
}

/// `routing.yaml` of the vault's state directory.
pub fn routing_file(vault_root: &Path) -> anyhow::Result<PathBuf> {
    state_dir(vault_root).map(|dir| dir.join(ROUTING_FILE))
}

/// The directory of the vault's state database: config files, `dispatcher.json`, launch inputs.
pub fn state_dir(vault_root: &Path) -> anyhow::Result<PathBuf> {
    ready(vault_root)?
        .config_dir
        .context("this state database has no directory for config files")
}

/// Reads one `meta` row.
pub fn meta_get(connection: &Connection, key: &str) -> rusqlite::Result<Option<String>> {
    connection
        .query_row(SELECT_META, [key], |row| row.get(0))
        .optional()
}

/// Writes one `meta` row.
pub fn meta_set(connection: &Connection, key: &str, value: &str) -> rusqlite::Result<()> {
    connection.execute(UPSERT_META, [key, value]).map(|_| ())
}

/// Loads the JSON document kept under `key`; absent, unreadable or invalid yields `None`.
pub fn load_document<T: DeserializeOwned>(vault_root: &Path, key: &str) -> Option<T> {
    let state = ready(vault_root).ok()?;
    let text = state
        .database
        .read(|connection| Ok(meta_get(connection, key)?))
        .ok()??;
    match serde_json::from_str(&text) {
        Ok(document) => Some(document),
        Err(error) => {
            tracing::warn!("invalid state document {key}: {error}; using defaults");
            None
        }
    }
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
