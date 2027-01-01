//! `aidp flow bug-create`: the bug issue a failed test raises under the ticket it tested.

use super::{branch_of, report_output};
use crate::ctx::{require_vault_at, Ctx};
use crate::models::command_output::CommandOutput;
use aidp_core::{models::enums::exit_status::ExitStatus, TypedExit};
use aidp_integrations::github_issues::GhIssuePort;
use aidp_tickets::models::constants::github::EXTRA_BUGS_AFTER_CAP;
use aidp_tickets::models::github_port::GithubPort;
use aidp_tickets::models::new_bug::NewBug;
use aidp_tickets::store::TicketStore;
use std::path::Path;

/// The ticket store of the vault; no vault exits as a missing resource.
fn open_store(ctx: &Ctx) -> anyhow::Result<TicketStore> {
    let vault =
        require_vault_at(ctx.vault_flag(), &ctx.workspace()).map_err(|error| TypedExit {
            status: ExitStatus::NotFound,
            message: error.to_string(),
        })?;
    TicketStore::open(&vault.root)
}

/// Raises the bug issue of ticket `key`, whose failure report is in `report_file`.
pub(super) fn bug_create(
    ctx: &Ctx,
    key: &str,
    report_file: Option<&Path>,
    body_file: Option<&Path>,
    summary: &str,
    allow_extra: bool,
) -> anyhow::Result<CommandOutput> {
    let store = open_store(ctx)?;
    create_with(
        &store,
        &GhIssuePort::new(),
        key,
        report_file,
        body_file,
        summary,
        allow_extra,
    )
}

/// [`bug_create`] over any store and port. The base branch of the bug is the branch of ticket `key`.
pub(crate) fn create_with(
    store: &TicketStore,
    port: &dyn GithubPort,
    key: &str,
    report_file: Option<&Path>,
    body_file: Option<&Path>,
    summary: &str,
    allow_extra: bool,
) -> anyhow::Result<CommandOutput> {
    let (ticket, _, _) = store.get(key)?;
    let base = branch_of(&ticket.key, ticket.r#type);
    let report = match report_file {
        Some(path) => std::fs::read_to_string(path).map_err(|error| TypedExit {
            status: ExitStatus::Usage,
            message: format!("report file {}: {error}", path.display()),
        })?,
        None => String::new(),
    };
    // The written body is optional: a missing or empty file is the fallback, never an error.
    let written = body_file
        .and_then(|path| std::fs::read_to_string(path).ok())
        .unwrap_or_default();
    let extra_bugs = if allow_extra { EXTRA_BUGS_AFTER_CAP } else { 0 };
    let bug = NewBug {
        parent_key: key,
        base: &base,
        summary,
        written: &written,
        report: &report,
    };
    let outcome = aidp_tickets::bug_ticket::create_allowing(store, port, &bug, extra_bugs)?;
    report_output(&outcome)
}

/// Re-arms the bug cap of ticket `key`: its closed bugs stop counting, once per guard window.
pub(super) fn bug_rearm(ctx: &Ctx, key: &str) -> anyhow::Result<CommandOutput> {
    let store = open_store(ctx)?;
    rearm_with(&store, &GhIssuePort::new(), key)
}

/// [`bug_rearm`] over any store and port.
pub(crate) fn rearm_with(
    store: &TicketStore,
    port: &dyn GithubPort,
    key: &str,
) -> anyhow::Result<CommandOutput> {
    let outcome = aidp_tickets::bug_ticket::rearm(store, port, key, chrono::Utc::now())?;
    report_output(&outcome)
}
