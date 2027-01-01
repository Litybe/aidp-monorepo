//! `aidp-state`: the one SQLite database for ticket, run, flow and daemon state; one [`StateDb`] per file and process ([`StateDb::shared`]).
//! Instants are integer epoch milliseconds (UTC) in `*_at_ms` columns, RFC 3339 only at the API edge; JSON goes in TEXT columns via [`to_json_text`].

#![cfg_attr(not(test), warn(clippy::disallowed_methods))]

#[cfg(test)]
#[path = "../../aidp-core/tests/unit/support/captured_logs.rs"]
pub(crate) mod captured_logs;

pub mod batched_import;
pub mod db;
pub mod import_state;
pub mod json_column;
pub mod meta;
pub mod migration_error;
pub mod migrations;
pub mod models;
pub mod owned_sessions;
pub mod path_rewrite;
pub mod paths;
pub mod plain_migration;
pub mod run_once;
pub mod session_paths_migration;
pub mod state_error;
#[cfg(feature = "statement-trace")]
pub mod statement_trace;
pub mod ui_prefs;
pub mod vault_binding;
pub mod wal;
