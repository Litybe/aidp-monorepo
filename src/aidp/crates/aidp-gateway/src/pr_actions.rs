//! Pull-request actions served by the daemon: ready, update-branch, merge and review threads.
//! Each action invalidates the PR status cache and publishes a bus event.

pub use crate::models::PrActionContext;
use crate::models::{
    ActionBody, MergeRequest, ReadyRequest, ThreadRepliedResult, ThreadReplyRequest,
    ThreadsResolveRequest, ThreadsResolvedResult, TicketStatusEvent, UpdateBranchRequest,
};
use crate::prs::{handle_status, ticket_key_of_branch, PrRouteError};
use aidp_gateway_base::models::constants::ticket_force::EVENT_TICKET_STATUS;
use aidp_integrations::models::enums::branch_fate::BranchFate;
use aidp_integrations::models::enums::check_policy::CheckPolicy;
use aidp_integrations::models::enums::thread_action::ThreadAction;
use aidp_integrations::models::merge_options::MergeOptions;
use aidp_integrations::models::merge_outcome::MergeOutcome;
use aidp_integrations::models::ready_outcome::ReadyOutcome;
use aidp_integrations::models::update_outcome::UpdateOutcome;
use aidp_integrations::pr_actions;
use aidp_tickets::ledger::{self, Event};
use aidp_tickets::model::{guard, Actor, Status, Ticket};
use aidp_tickets::store::{or_warn, TicketStore};
use aidp_util::repo_slug::REPO_SEPARATOR;
use serde::Serialize;
use serde_json::Value;
use tracing::{error, warn};

pub const EVENT_READY_CHANGED: &str = "pr.ready_changed";
pub const EVENT_BRANCH_UPDATED: &str = "pr.branch_updated";
pub const EVENT_MERGED: &str = "pr.merged";
pub const EVENT_THREAD_REPLIED: &str = "pr.thread_replied";
pub const EVENT_THREADS_RESOLVED: &str = "pr.threads_resolved";
pub const MERGED_FROM_VIEWER_REASON: &str = "merged-from-viewer";

const MERGE_OPTIONS: MergeOptions = MergeOptions {
    branch: BranchFate::Delete,
    checks: CheckPolicy::Require,
};

fn repo_name(repo: &str) -> &str {
    repo.rsplit(REPO_SEPARATOR).next().unwrap_or(repo)
}

fn head_ref(ctx: &PrActionContext<'_>, repo: &str, number: u64) -> Option<String> {
    let status = handle_status(ctx.cache, repo, number, false).ok()?;
    Some(status.head.name)
}

/// The ticket carrying the PR: by recorded PR number and service, else by the `feat/<KEY>` head ref.
fn find_ticket(
    ctx: &PrActionContext<'_>,
    store: &TicketStore,
    repo: &str,
    number: u64,
) -> Option<Ticket> {
    let service = repo_name(repo);
    if let Some(ticket) = or_warn(store.find_by_pr(service, number)) {
        return Some(ticket);
    }
    let branch = head_ref(ctx, repo, number)?;
    let key = ticket_key_of_branch(&branch)?;
    store
        .get(key)
        .inspect_err(|error| warn!("cannot read ticket {key} of {repo}#{number}: {error:#}"))
        .ok()
        .map(|(ticket, _, _)| ticket)
}

fn open_store(ctx: &PrActionContext<'_>) -> Option<TicketStore> {
    TicketStore::open(ctx.vault_root?)
        .inspect_err(|error| warn!("cannot open the ticket store: {error:#}"))
        .ok()
}

/// Moves an `in-review` ticket to `done` as the human who merged it, journaled like any transition.
fn move_to_done(ctx: &PrActionContext<'_>, store: &TicketStore, key: &str) -> Option<Ticket> {
    let moved = store.update_with(key, |ticket, _, _| {
        let from = ticket.status;
        if from != Status::InReview || guard(from, Status::Done, Actor::Human, false).is_err() {
            return Ok(None);
        }
        ticket.status = Status::Done;
        Ok(Some(from))
    });
    let (ticket, from) = match moved {
        Ok((ticket, Some(from))) => (ticket, from),
        Ok((_, None)) => return None,
        Err(error) => {
            error!("cannot save {key} after merge: {error}");
            return None;
        }
    };
    let event = Event::new(key, Some(from), Status::Done, Actor::Human)
        .with_reason(MERGED_FROM_VIEWER_REASON.to_string());
    ledger::append(store.vault_root(), &event);
    let payload = TicketStatusEvent {
        key,
        status: Status::Done.as_str(),
    };
    if let Ok(value) = serde_json::to_value(payload) {
        ctx.bus.emit(EVENT_TICKET_STATUS, value);
    }
    Some(ticket)
}

fn finish<T: Serialize>(
    ctx: &PrActionContext<'_>,
    event: &str,
    repo: &str,
    number: u64,
    result: T,
    ticket: Option<&Ticket>,
) -> Result<Value, PrRouteError> {
    ctx.cache.invalidate(ctx.bus, repo, number);
    let body = ActionBody {
        repo: repo.to_string(),
        number,
        result,
        ticket: ticket.map(|found| found.key.clone()),
    };
    let value = serde_json::to_value(body)?;
    ctx.bus.emit(event, value.clone());
    Ok(value)
}

/// Marks a PR ready for review, or back to draft; only the ready direction touches Jira.
pub fn handle_ready(
    ctx: &PrActionContext<'_>,
    request: ReadyRequest,
) -> Result<Value, PrRouteError> {
    let outcome: ReadyOutcome =
        pr_actions::pr_ready(request.number, Some(&request.repo), request.draft)
            .map_err(PrRouteError::from)?;
    let store = open_store(ctx);
    let ticket = store
        .as_ref()
        .and_then(|store| find_ticket(ctx, store, &request.repo, request.number));
    finish(
        ctx,
        EVENT_READY_CHANGED,
        &request.repo,
        request.number,
        outcome,
        ticket.as_ref(),
    )
}

/// Rebases the PR branch onto its base.
pub fn handle_update_branch(
    ctx: &PrActionContext<'_>,
    request: UpdateBranchRequest,
) -> Result<Value, PrRouteError> {
    let outcome: UpdateOutcome = pr_actions::pr_update_branch(request.number, Some(&request.repo))
        .map_err(PrRouteError::from)?;
    let ticket =
        open_store(ctx).and_then(|store| find_ticket(ctx, &store, &request.repo, request.number));
    finish(
        ctx,
        EVENT_BRANCH_UPDATED,
        &request.repo,
        request.number,
        outcome,
        ticket.as_ref(),
    )
}

/// Merges a PR whose head still is `expectedHeadSha`, then closes out its ticket.
pub fn handle_merge(
    ctx: &PrActionContext<'_>,
    request: MergeRequest,
) -> Result<Value, PrRouteError> {
    let outcome: MergeOutcome = pr_actions::pr_merge(
        request.number,
        Some(&request.repo),
        &request.expected_head_sha,
        MERGE_OPTIONS,
    )
    .map_err(PrRouteError::from)?;
    let store = open_store(ctx);
    let mut ticket = store
        .as_ref()
        .and_then(|store| find_ticket(ctx, store, &request.repo, request.number));
    if let (true, Some(store), Some(found)) = (outcome.merged(), &store, &ticket) {
        if let Some(moved) = move_to_done(ctx, store, &found.key) {
            ticket = Some(moved);
        }
    }
    finish(
        ctx,
        EVENT_MERGED,
        &request.repo,
        request.number,
        outcome,
        ticket.as_ref(),
    )
}

/// Replies on one review thread.
pub fn handle_thread_reply(
    ctx: &PrActionContext<'_>,
    request: ThreadReplyRequest,
) -> Result<Value, PrRouteError> {
    pr_actions::thread_reply(&request.thread_id, &request.body).map_err(PrRouteError::from)?;
    let result = ThreadRepliedResult {
        thread_id: request.thread_id,
        replied: true,
    };
    finish(
        ctx,
        EVENT_THREAD_REPLIED,
        &request.repo,
        request.number,
        result,
        None,
    )
}

/// Resolves (or unresolves) review threads; each id reports its own result.
pub fn handle_threads_resolve(
    ctx: &PrActionContext<'_>,
    request: ThreadsResolveRequest,
) -> Result<Value, PrRouteError> {
    let results = pr_actions::thread_resolve(
        &request.thread_ids,
        ThreadAction::from_unresolve(request.unresolve),
    );
    let result = ThreadsResolvedResult {
        unresolve: request.unresolve,
        results,
    };
    finish(
        ctx,
        EVENT_THREADS_RESOLVED,
        &request.repo,
        request.number,
        result,
        None,
    )
}

#[cfg(test)]
#[path = "../tests/unit/pr_actions_tests.rs"]
mod tests;
