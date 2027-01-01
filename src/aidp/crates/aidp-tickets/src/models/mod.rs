//! Data-model support for this crate: named constants and enums, kept apart
//! from `model.rs`'s own domain types.

pub mod adopted_pr;
pub(crate) mod archive_reply;
pub mod bad_fragment;
pub mod blocker_link;
pub mod budget_inputs;
pub mod bug_rearm;
pub mod constants;
pub mod created_issue;
pub mod enums;
pub mod event;
pub mod github_issue;
pub mod github_meta;
pub mod github_port;
pub(crate) mod import_notes_reply;
pub(crate) mod key_reply;
pub mod list_filter;
pub mod local_ticket;
pub mod milestone;
pub mod new_bug;
pub mod note_issue;
pub mod note_sync;
pub mod plan_inputs;
pub(crate) mod route_batch_reply;
pub mod rule;
pub mod rule_criteria;
pub(crate) mod show_reply;
pub mod ticket_child;
pub mod ticket_links;
pub mod ticket_move;
pub mod token_amount;
pub mod track;
pub(crate) mod transition_reply;
