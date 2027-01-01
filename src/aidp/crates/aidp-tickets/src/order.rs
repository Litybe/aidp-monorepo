//! Dequeue sort key: manual priority, milestone, priority, source, issue
//! number, created, key (plan §3.2, G5).
//!
//! The order is total and stable: every component of the tuple is itself
//! totally ordered, and the final component (`key`) is unique per ticket, so
//! no two distinct tickets ever compare equal.

use crate::model::Ticket;
use chrono::{DateTime, Utc};

/// The dequeue sort key of a ticket, all components ascending.
pub type SortKey = (
    u8,
    u8,
    u8,
    DateTime<Utc>,
    String,
    u8,
    u8,
    u64,
    DateTime<Utc>,
    String,
);

/// `(manual, milestone missing, due date missing, due date, milestone title, priority_rank,
/// source rank, issue number, created, key)`, all ascending:
///
/// 1. a ticket with `autopilot.manual_priority == Some(true)` (promoted from
///    the front or `aidp ticket start`) sorts before every other;
/// 2. then the nearest milestone: a ticket in a milestone before one without,
///    an earlier due date first (a milestone without a due date after the
///    dated ones), then the milestone title;
/// 3. then the priority — the `prio:high` / `prio:low` labels of a GitHub
///    mirror land in `priority_rank`;
/// 4. then a GitHub mirror before a local ticket, then the issue number
///    (local tickets have none), then FIFO on `created`, then the key.
pub fn sort_key(t: &Ticket) -> SortKey {
    let manual_priority_rank = if t.autopilot.manual_priority == Some(true) {
        0
    } else {
        1
    };
    let milestone = t.milestone.as_ref();
    let due = milestone.and_then(|m| m.due_on);
    (
        manual_priority_rank,
        u8::from(milestone.is_none()),
        u8::from(due.is_none()),
        due.unwrap_or(DateTime::<Utc>::MIN_UTC),
        milestone.map(|m| m.title.clone()).unwrap_or_default(),
        t.priority_rank,
        t.source.rank(),
        t.github.as_ref().map_or(u64::MAX, |g| g.number),
        t.created,
        t.key.clone(),
    )
}

/// Sort `tickets` into dequeue order. Ties are impossible in practice (the
/// key is the final tie-break and keys are unique), but the sort is stable
/// regardless: `Vec::sort_by_key` never reorders elements whose keys compare
/// equal.
pub fn sort(tickets: &mut [Ticket]) {
    tickets.sort_by_key(sort_key);
}

#[cfg(test)]
#[path = "../tests/unit/order_tests.rs"]
mod tests;
