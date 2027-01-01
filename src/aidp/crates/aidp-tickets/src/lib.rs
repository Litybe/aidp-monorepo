//! `aidp-tickets`: the ticket domain model and store for the backlog kept in the
//! state database (SQLite): local tickets and mirrors of GitHub issues.
//!
//! This crate never resolves the vault itself: every entry point takes an
//! already-resolved `vault_root: &Path` from its caller, and it reads no
//! process environment. The domain defines the `GithubPort` port and the
//! `GithubIssue` value; adapters (`aidp-integrations`) implement the port and
//! depend on this crate, never the reverse.

#![cfg_attr(not(test), warn(clippy::disallowed_methods))]

pub mod blockers;
pub mod budget;
pub mod budget_ticket;
pub mod bug_ticket;
pub mod cli;
pub mod complexity;
pub mod config;
pub mod dispatcher_state;
pub mod github_sync;
mod import;
pub mod ledger;
pub mod lifecycle;
pub mod links;
pub mod model;
pub mod models;
pub mod night_mode;
pub mod note;
pub mod note_sync;
pub mod order;
pub mod plan;
pub mod routing;
pub mod safe_name;
pub mod state_access;
pub mod state_labels;
pub mod store;
pub mod testing;
pub mod ticket_machine;
pub mod ticket_purge;
pub mod ticket_route;
mod ticket_rows;
pub mod transition;

pub use aidp_core::Format as Fmt;
pub use cli::{BodySource, ListQuery, NewTicket, PlanOutput, TicketEdit};
pub use models::enums::SkipReason;
pub use models::track::Track;

#[cfg(test)]
#[path = "../tests/unit/enum_labels_tests.rs"]
mod enum_labels_tests;
