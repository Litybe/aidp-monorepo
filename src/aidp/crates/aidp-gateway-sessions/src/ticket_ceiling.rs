//! The per-ticket ceilings applied to the flows: `budget.per_ticket` (tokens, by route) and
//! `budget.pixellab.per_ticket` (generations). The flow executor asks `exceeded` before it starts a
//! pipeline step; an approved "continue?" calls `raise`, which lifts the ceilings of that ticket only.

use crate::models::ticket_budget_block::TicketBudgetBlock;
use crate::models::ticket_pixellab_block::TicketPixellabBlock;
use crate::run_costs::{route_of_key_in, RunCosts};
use crate::ticket_cost::{session_tokens, ticket_of};
use crate::ticket_route::template_route_of;
use aidp_gateway_base::models::ceiling_hit::CeilingHit;
use aidp_gateway_base::models::session_record::SessionRecord;
use aidp_tickets::budget_ticket::{check, exceeded_prompt, TicketBudgetCheck, TicketCeilings};
use aidp_tickets::models::enums::budget_route::BudgetRoute;
use aidp_tickets::store::TicketStore;
use std::path::Path;

struct TicketUse {
    route: Option<BudgetRoute>,
    tokens: u64,
    generations: u32,
}

fn usage_of(index: &RunCosts, vault: &Path, key: &str, records: &[SessionRecord]) -> TicketUse {
    let tokens = records
        .iter()
        .filter(|record| ticket_of(record) == Some(key))
        .map(|record| session_tokens(record).total())
        .sum();
    let store = TicketStore::open(vault).ok();
    TicketUse {
        route: route_of_key_in(index, store.as_ref(), key, || {
            template_route_of(records, key)
        })
        .as_deref()
        .and_then(BudgetRoute::parse),
        tokens,
        generations: index.pixellab_of(key).generations,
    }
}

/// The ceiling `key` reached, `None` while it is within its tokens and its generations.
pub fn exceeded(vault: Option<&Path>, key: &str, records: &[SessionRecord]) -> Option<CeilingHit> {
    let vault = vault?;
    let config = aidp_tickets::config::load(vault).budget;
    let ceilings = TicketCeilings::load(vault);
    let used = usage_of(&RunCosts::open(Some(vault)), vault, key, records);
    let token_limit = ceilings.token_limit(&config.per_ticket, used.route, key);
    if check(used.tokens, token_limit).is_exceeded() {
        return Some(hit(key, "tokens", used.tokens, token_limit));
    }
    let generation_limit = u64::from(ceilings.generation_limit(config.pixellab.per_ticket, key));
    let generations = u64::from(used.generations);
    check(generations, generation_limit)
        .is_exceeded()
        .then(|| hit(key, "générations Pixellab", generations, generation_limit))
}

fn hit(key: &str, what: &'static str, used: u64, limit: u64) -> CeilingHit {
    CeilingHit {
        what,
        used,
        limit,
        prompt: exceeded_prompt(key, what, used, limit),
    }
}

/// Lifts the ceilings of `key` by one more allowance on top of what it used.
pub fn raise(vault: Option<&Path>, key: &str, records: &[SessionRecord]) -> anyhow::Result<()> {
    let Some(vault) = vault else {
        return Ok(());
    };
    let config = aidp_tickets::config::load(vault).budget;
    let used = usage_of(&RunCosts::open(Some(vault)), vault, key, records);
    TicketCeilings::update(vault, |ceilings| {
        ceilings.raise(
            key,
            used.tokens,
            config.per_ticket.limit_for(used.route),
            used.generations,
            config.pixellab.per_ticket,
        );
    })
}

/// The `budget` and `pixellab` blocks of `GET /api/tickets/:key/cost`.
pub fn report(
    vault: &Path,
    key: &str,
    records: &[SessionRecord],
) -> (TicketBudgetBlock, TicketPixellabBlock) {
    let config = aidp_tickets::config::load(vault).budget;
    let ceilings = TicketCeilings::load(vault);
    let index = RunCosts::open(Some(vault));
    let used = usage_of(&index, vault, key, records);
    let configured = config.per_ticket.limit_for(used.route);
    let limit = ceilings.token_limit(&config.per_ticket, used.route, key);
    let raised_to = ceilings
        .tokens
        .get(key)
        .copied()
        .filter(|raised| *raised > configured);
    let exceeded = matches!(
        check(used.tokens, limit),
        TicketBudgetCheck::Exceeded { .. }
    );
    let usage = index.pixellab_of(key);
    let budget = TicketBudgetBlock {
        exceeded,
        limit_tokens: limit,
        raised_to,
        used_tokens: used.tokens,
    };
    let pixellab = TicketPixellabBlock {
        generations: usage.generations,
        limit: ceilings.generation_limit(config.pixellab.per_ticket, key),
        runs: usage.runs,
        spent: usage.spent,
    };
    (budget, pixellab)
}

#[cfg(test)]
#[path = "../tests/unit/ticket_ceiling_tests.rs"]
mod tests;
