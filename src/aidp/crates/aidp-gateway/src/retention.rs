//! The one place the retention period of purged detail is read.

use chrono::{DateTime, Duration, Utc};

/// The instant before which final entities lose their detail (`gateway.detail_retention_days` ago); `None` when the purge is off.
pub fn detail_cutoff() -> Option<DateTime<Utc>> {
    let days = aidp_core::settings::current()
        .gateway
        .detail_retention_days();
    (days > 0).then(|| Utc::now() - Duration::days(i64::from(days)))
}
