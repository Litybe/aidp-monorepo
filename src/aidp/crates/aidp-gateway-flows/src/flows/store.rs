//! Flow persistence: the `flows` and `flow_journal` tables of the state database. Reports and
//! inputs stay documents under `Pipelines/<repo>/<KEY>/flow/`.

use super::ticket_snapshot::ticket_service;
use crate::models::flow_split_state::FlowSplitState;
use crate::models::flow_store_error::FlowStoreError;
use crate::models::Runtime;
use crate::models::{IndexEntry, JournalLine};
use aidp_flows::{FlowDef, FlowState, FlowStatus, StepStatus};
use aidp_gateway_base::models::constants::flow_sql::*;
use aidp_state::db::StateDb;
use aidp_util::carried_error::CarriedError;
use aidp_util::first_free::first_free;
use aidp_util::names::PIPELINES_DIR;
use aidp_util::sync::lock;
use rusqlite::{params, OptionalExtension, Row};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// The stored state, runtime and journal of one flow, as text for an evidence bundle.
pub struct FlowExport {
    pub state: String,
    pub runtime: String,
    pub journal: String,
}

/// Splits `state` into what `flows.state` keeps and what `flow_cold` keeps; an empty definition is stored as none.
pub(super) fn split_state(state: &FlowState) -> anyhow::Result<FlowSplitState> {
    let mut value = serde_json::to_value(state)?;
    let object = value
        .as_object_mut()
        .ok_or_else(|| anyhow::anyhow!("a flow state is a JSON object"))?;
    let def = object.remove(STATE_DEF_KEY);
    let ticket = object.remove(STATE_TICKET_KEY).unwrap_or(Value::Null);
    let bare = state.def
        == FlowDef {
            id: state.def.id.clone(),
            ..FlowDef::default()
        };
    Ok(FlowSplitState {
        hot: value.to_string(),
        def: match def {
            Some(def) if !bare => Some(def.to_string()),
            _ => None,
        },
        ticket: ticket.to_string(),
    })
}

/// Stores the cold part of the flow row `key`, which the same transaction wrote first.
pub(super) fn write_cold(
    transaction: &rusqlite::Connection,
    key: &str,
    split: &FlowSplitState,
) -> anyhow::Result<()> {
    transaction.execute(UPSERT_FLOW_COLD, params![key, split.def, split.ticket])?;
    Ok(())
}

/// The full state object of a stored flow: the hot text with the definition and ticket put back;
/// a purged definition comes back as the bare one named after the flow.
fn join_state(
    hot: &str,
    def: Option<&str>,
    ticket: Option<&str>,
    flow: &str,
) -> anyhow::Result<Value> {
    let mut value: Value = serde_json::from_str(hot)?;
    let object = value
        .as_object_mut()
        .ok_or_else(|| anyhow::anyhow!("a flow state is a JSON object"))?;
    if !object.contains_key(STATE_DEF_KEY) {
        let def = match def {
            Some(text) => serde_json::from_str(text)?,
            None => serde_json::to_value(FlowDef {
                id: flow.to_string(),
                ..FlowDef::default()
            })?,
        };
        object.insert(STATE_DEF_KEY.to_string(), def);
    }
    if !object.contains_key(STATE_TICKET_KEY) {
        let ticket = match ticket {
            Some(text) => serde_json::from_str(text)?,
            None => Value::Null,
        };
        object.insert(STATE_TICKET_KEY.to_string(), ticket);
    }
    Ok(value)
}

/// Serialises every flow write of the process, so `freeze` waits for the one in progress.
static IO_GUARD: Mutex<()> = Mutex::new(());

/// Database access to flow runs, plus the paths of their documents.
pub struct FlowStore {
    vault_root: PathBuf,
    state_dir: PathBuf,
    frozen: AtomicBool,
    database: Mutex<Option<Arc<StateDb>>>,
}

fn flow_row(row: &Row<'_>) -> rusqlite::Result<IndexEntry> {
    let status: String = row.get(4)?;
    Ok(IndexEntry {
        key: row.get(0)?,
        repo: row.get(1)?,
        service: row.get(2)?,
        flow: row.get(3)?,
        status: FlowStatus::from_label(&status).unwrap_or_else(|| {
            tracing::warn!(%status, "unknown stored flow status read as failed");
            FlowStatus::Failed
        }),
        current: row.get(5)?,
        updated_at: row.get(6)?,
    })
}

impl FlowStore {
    pub fn new(vault_root: PathBuf, state_dir: PathBuf) -> Self {
        FlowStore {
            vault_root,
            state_dir,
            frozen: AtomicBool::new(false),
            database: Mutex::new(None),
        }
    }

    /// Stops persistence after the last in-progress write has completed.
    pub fn freeze(&self) {
        let _guard = lock(&IO_GUARD);
        self.frozen.store(true, Ordering::SeqCst);
    }

    fn require_writable(&self) -> anyhow::Result<()> {
        if self.frozen.load(Ordering::SeqCst) {
            return Err(aidp_core::domain_error::DomainError::ShuttingDown.into());
        }
        Ok(())
    }

    /// The state database, opened (and the legacy flow files imported) on first use.
    pub fn database(&self) -> anyhow::Result<Arc<StateDb>> {
        let mut slot = lock(&self.database);
        if let Some(database) = slot.as_ref() {
            return Ok(database.clone());
        }
        let database = StateDb::shared(&aidp_state::paths::db_path(&self.state_dir))?;
        if let Err(error) =
            super::import::import_vault(&database, &self.vault_root, &self.state_dir)
        {
            tracing::warn!(%error, "legacy flows not imported");
        }
        *slot = Some(database.clone());
        Ok(database)
    }

    pub fn vault_root(&self) -> &Path {
        &self.vault_root
    }

    /// `<vault>/Pipelines/<repo>/<KEY>`.
    pub fn ticket_dir(&self, repo: &str, key: &str) -> PathBuf {
        self.vault_root.join(PIPELINES_DIR).join(repo).join(key)
    }

    /// `<vault>/Pipelines/<repo>/<KEY>/flow`, holding only reports and inputs.
    pub fn flow_dir(&self, repo: &str, key: &str) -> PathBuf {
        self.ticket_dir(repo, key).join(FLOW_DIR)
    }

    pub fn inputs_dir(&self, repo: &str, key: &str) -> PathBuf {
        self.flow_dir(repo, key).join(INPUTS_DIR)
    }

    fn query_text(&self, sql: &str, key: &str) -> anyhow::Result<Option<String>> {
        self.database()?.read(|connection| {
            Ok(connection
                .query_row(sql, [key], |row| row.get::<_, String>(0))
                .optional()?)
        })
    }

    /// The stored state of `key` with its cold part put back; `None` when it has no row.
    fn stored_state(&self, key: &str) -> anyhow::Result<Option<Value>> {
        let row = self.database()?.read(|connection| {
            Ok(connection
                .query_row(SELECT_STATE, [key], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, Option<String>>(1)?,
                        row.get::<_, Option<String>>(2)?,
                        row.get::<_, String>(3)?,
                    ))
                })
                .optional()?)
        })?;
        row.map(|(hot, def, ticket, flow)| {
            join_state(&hot, def.as_deref(), ticket.as_deref(), &flow)
        })
        .transpose()
    }

    /// The state of run `key`; `None` only when it has none, an unreadable row being an error.
    pub fn read_state(&self, key: &str) -> Result<Option<FlowState>, CarriedError> {
        self.stored_state(key)
            .and_then(|value| Ok(value.map(serde_json::from_value).transpose()?))
            .map_err(|cause| FlowStoreError::carried(key, &cause))
    }

    /// [`Self::read_state`] for displays: an unreadable state is logged and shown as absent.
    pub fn load_state(&self, _repo: &str, key: &str) -> Option<FlowState> {
        self.read_state(key)
            .map_err(|error| tracing::warn!(%error, "flow state not shown"))
            .ok()
            .flatten()
    }

    /// Upserts the flow row: state, status, current step and activity flag; the definition and
    /// ticket snapshot go to the cold row, rewritten only when they differ.
    pub fn save_state(&self, repo: &str, state: &FlowState, now: &str) -> anyhow::Result<()> {
        self.save_state_with_journal(repo, state, now, &[])
    }

    /// [`Self::save_state`] and the journal lines the transition produced, in one transaction.
    pub fn save_state_with_journal(
        &self,
        repo: &str,
        state: &FlowState,
        now: &str,
        lines: &[JournalLine],
    ) -> anyhow::Result<()> {
        let _guard = lock(&IO_GUARD);
        self.require_writable()?;
        let split = split_state(state)?;
        let status = state.status.as_wire();
        self.database()?.write(|transaction| {
            transaction.execute(
                UPSERT_FLOW,
                params![
                    state.key,
                    repo,
                    ticket_service(&state.ticket),
                    state.def.id,
                    status,
                    state.current,
                    i64::from(is_active(state.status)),
                    now,
                    split.hot
                ],
            )?;
            write_cold(transaction, &state.key, &split)?;
            for line in lines {
                transaction.execute(
                    INSERT_JOURNAL,
                    params![state.key, line.at, line.line, line.actor, line.id],
                )?;
            }
            Ok(())
        })
    }

    pub fn append_journal(&self, _repo: &str, key: &str, line: &JournalLine) {
        let _guard = lock(&IO_GUARD);
        if self.frozen.load(Ordering::SeqCst) {
            return;
        }
        let written = self.database().and_then(|database| {
            database.write(|transaction| {
                transaction.execute(
                    INSERT_JOURNAL,
                    params![key, line.at, line.line, line.actor, line.id],
                )?;
                Ok(())
            })
        });
        if let Err(error) = written {
            tracing::warn!(%error, key, "flow journal line not written");
        }
    }

    pub fn read_journal(&self, _repo: &str, key: &str) -> Result<Vec<JournalLine>, CarriedError> {
        self.database()
            .and_then(|database| {
                database.read(|connection| {
                    let mut statement = connection.prepare_cached(SELECT_JOURNAL)?;
                    let lines = statement
                        .query_map([key], |row| {
                            Ok(JournalLine {
                                at: row.get(0)?,
                                line: row.get(1)?,
                                actor: row.get(2)?,
                                id: row.get(3)?,
                            })
                        })?
                        .collect::<Result<Vec<_>, _>>()?;
                    Ok(lines)
                })
            })
            .map_err(|cause| FlowStoreError::carried(key, &cause))
    }

    /// The runtime of run `key`, empty when it has none. Read it this way before writing it back:
    /// an unreadable row is an error.
    pub fn read_runtime(&self, _repo: &str, key: &str) -> Result<Runtime, CarriedError> {
        self.query_text(SELECT_RUNTIME, key)
            .and_then(|text| match text {
                Some(text) => Ok(serde_json::from_str(&text)?),
                None => Ok(Runtime::default()),
            })
            .map_err(|cause| FlowStoreError::carried(key, &cause))
    }

    /// [`Self::read_runtime`] for displays: an unreadable runtime is logged and shown as empty.
    pub fn load_runtime(&self, repo: &str, key: &str) -> Runtime {
        self.read_runtime(repo, key).unwrap_or_else(|error| {
            tracing::warn!(%error, "flow runtime not shown");
            Runtime::default()
        })
    }

    pub fn save_runtime(&self, repo: &str, key: &str, runtime: &Runtime) -> anyhow::Result<()> {
        let _guard = lock(&IO_GUARD);
        self.require_writable()?;
        let text = serde_json::to_string(runtime)?;
        self.database()?.write(|transaction| {
            transaction.execute(UPSERT_RUNTIME, params![key, repo, text])?;
            Ok(())
        })
    }

    /// Drops the definition, journal and reports of the final flows last changed before `cutoff`, at
    /// most `limit` of them; the summary row, ticket snapshot and runtime stay. Returns their keys.
    pub fn purge_details(&self, cutoff: &str, limit: usize) -> anyhow::Result<Vec<String>> {
        let _guard = lock(&IO_GUARD);
        self.require_writable()?;
        let purged = self.database()?.write(|transaction| {
            let flows = transaction
                .prepare_cached(SELECT_PURGEABLE_FLOWS)?
                .query_map(params![cutoff, limit as i64], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            for (_, key) in &flows {
                transaction.execute(PURGE_FLOW_DEFINITION, [key])?;
                transaction.execute(DELETE_FLOW_JOURNAL, [key])?;
                transaction.execute(MARK_FLOW_PURGED, [key])?;
            }
            Ok(flows)
        })?;
        for (repo, key) in &purged {
            if !repo.is_empty() && !key.is_empty() {
                let reports = self.flow_dir(repo, key).join(REPORTS_DIR);
                aidp_gateway_base::purge_paths::remove_dir(&reports, REPORTS_DIR, false);
            }
        }
        Ok(purged.into_iter().map(|(_, key)| key).collect())
    }

    /// True once the detail of the final flow `key` was purged: it has no definition or journal left.
    pub fn detail_purged(&self, key: &str) -> Result<bool, CarriedError> {
        self.database()
            .and_then(|database| {
                database.read(|connection| {
                    Ok(connection
                        .query_row(SELECT_FLOW_PURGED, [key], |row| row.get::<_, bool>(0))
                        .optional()?
                        .unwrap_or(false))
                })
            })
            .map_err(|cause| FlowStoreError::carried(key, &cause))
    }

    /// Stores a test report as `reports/<n>.md`, numbered by the counter of the flow row.
    pub fn write_report(&self, repo: &str, key: &str, text: &str) -> anyhow::Result<PathBuf> {
        let _guard = lock(&IO_GUARD);
        self.require_writable()?;
        let dir = self.flow_dir(repo, key).join(REPORTS_DIR);
        std::fs::create_dir_all(&dir)?;
        let number: i64 = self.database()?.write(|transaction| {
            Ok(transaction
                .query_row(BUMP_REPORT_COUNT, [key], |row| row.get(0))
                .optional()?
                .unwrap_or(1))
        })?;
        let path =
            first_free(|attempt| dir.join(format!("{}.{REPORT_EXTENSION}", number + attempt - 1)));
        aidp_util::fs::write_atomic(&path, text.as_bytes())?;
        Ok(path)
    }

    fn entries(&self, sql: &str) -> BTreeMap<String, IndexEntry> {
        let Ok(database) = self.database() else {
            return BTreeMap::new();
        };
        database
            .read(|connection| {
                let mut statement = connection.prepare_cached(sql)?;
                let rows = statement
                    .query_map([], flow_row)?
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(rows)
            })
            .map_err(|error| tracing::warn!(%error, "flow index not read"))
            .unwrap_or_default()
            .into_iter()
            .map(|entry| (entry.key.clone(), entry))
            .collect()
    }

    /// Every flow known to the daemon.
    pub fn index(&self) -> BTreeMap<String, IndexEntry> {
        self.entries(SELECT_ALL_FLOWS)
    }

    /// Only the flows that still own their ticket, read through the activity index.
    pub fn index_active(&self) -> BTreeMap<String, IndexEntry> {
        self.entries(SELECT_ACTIVE_FLOWS)
    }

    /// The active flows that may serve ticket `ticket`, most recently updated first.
    pub fn index_active_naming(&self, ticket: &str) -> Vec<IndexEntry> {
        let Ok(database) = self.database() else {
            return Vec::new();
        };
        database
            .read(|connection| {
                let mut statement = connection.prepare_cached(SELECT_ACTIVE_FLOWS_NAMING)?;
                let rows = statement
                    .query_map([ticket], flow_row)?
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(rows)
            })
            .map_err(|error| tracing::warn!(%error, "flow index not read"))
            .unwrap_or_default()
    }

    /// The index row of run `key`; an unreadable row is an error.
    pub fn read_index_entry(&self, key: &str) -> Result<Option<IndexEntry>, CarriedError> {
        self.database()
            .and_then(|database| {
                database.read(|connection| {
                    Ok(connection
                        .query_row(SELECT_ONE_FLOW, [key], flow_row)
                        .optional()?)
                })
            })
            .map_err(|cause| FlowStoreError::carried(key, &cause))
    }

    /// [`Self::read_index_entry`] for displays: an unreadable row is logged and shown as unknown.
    pub fn index_get(&self, key: &str) -> Option<IndexEntry> {
        self.read_index_entry(key).unwrap_or_else(|error| {
            tracing::warn!(%error, "flow index row not shown");
            None
        })
    }

    /// The state, runtime and journal of a flow as text, for the doctor evidence bundle.
    pub fn export(&self, repo: &str, key: &str) -> Option<FlowExport> {
        let database = self.database().ok()?;
        let (hot, def, ticket, flow, runtime) = database
            .read(|connection| {
                Ok(connection
                    .query_row(SELECT_EXPORT, [key], |row| {
                        Ok((
                            row.get::<_, String>(0)?,
                            row.get::<_, Option<String>>(1)?,
                            row.get::<_, Option<String>>(2)?,
                            row.get::<_, String>(3)?,
                            row.get::<_, String>(4)?,
                        ))
                    })
                    .optional()?)
            })
            .ok()
            .flatten()?;
        let state = join_state(&hot, def.as_deref(), ticket.as_deref(), &flow)
            .map(|value| value.to_string())
            .unwrap_or(hot);
        let journal = self
            .read_journal(repo, key)
            .unwrap_or_else(|error| {
                tracing::warn!(%error, "flow journal not exported");
                Vec::new()
            })
            .iter()
            .filter_map(|line| serde_json::to_string(line).ok())
            .collect::<Vec<_>>()
            .join("\n");
        Some(FlowExport {
            state: pretty(&state),
            runtime: pretty(&runtime),
            journal,
        })
    }
}

fn pretty(raw: &str) -> String {
    serde_json::from_str::<Value>(raw)
        .and_then(|value| serde_json::to_string_pretty(&value))
        .unwrap_or_else(|_| raw.to_string())
}

/// True while the run still owns its ticket: anything but done or aborted.
/// A failed or escalated run waits for a retry, a skip or an abort.
pub fn is_active(status: FlowStatus) -> bool {
    !matches!(status, FlowStatus::Done | FlowStatus::Aborted)
}

/// True when the step is parked on something other than the executor.
pub fn is_waiting(status: StepStatus) -> bool {
    matches!(
        status,
        StepStatus::WaitingHuman | StepStatus::WaitingExternal
    )
}

#[cfg(test)]
#[path = "../../tests/unit/flow_store_tests.rs"]
mod tests;
