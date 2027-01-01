//! The one place the retention period of purged detail is read.

use chrono::{DateTime, Duration, Utc};

/// The instant before which final entities lose their detail (`gateway.detail_retention_days` ago); `None` when the purge is off.
pub fn detail_cutoff() -> Option<DateTime<Utc>> {
    let days = aidp_core::settings::current()
        .gateway
        .detail_retention_days();
    (days > 0).then(|| Utc::now() - Duration::days(i64::from(days)))
}

/// Drops, in one batch, the body, extra keys and journal of the tickets archived over the retention period ago; their rows stay. Returns how many.
pub fn purge_archived_tickets(database: &aidp_state::db::StateDb) -> usize {
    let Some(cutoff) = detail_cutoff() else {
        return 0;
    };
    let limit = crate::models::constants::session_sql::SESSION_PURGE_BATCH;
    match aidp_tickets::ticket_purge::purge_details(database, cutoff.timestamp_millis(), limit) {
        Ok(count) => {
            if count > 0 {
                tracing::info!("purged the detail of {count} archived ticket(s)");
            }
            count
        }
        Err(error) => {
            tracing::warn!("archived ticket detail not purged: {error:#}");
            0
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/retention_tests.rs"]
mod tests;
