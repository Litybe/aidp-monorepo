//! Usage: two pure things behind `GET /api/usage` and `GET /api/usage/rate-limit`.
//!
//! (1) A pure aggregation over the session records the daemon already keeps,
//! grouped by day / project / template / origin — no I/O, no disk fixtures,
//! same pure/impure split as `inbox.rs` (see that module's header).
//!
//! (2) The append-only history of the `rate_limit` snapshots the claude CLI
//! emits, which today only ever lives in memory and is lost on restart. This
//! module owns the on-disk file format (`store::append_jsonl`/`read_jsonl`)
//! and the "what can we trust right after a restart" query.
//!
//! No price table, no dependency on `aidp-core`: `SessionRecord.cost_usd` is
//! already filled in from the CLI's own `total_cost_usd`, so the aggregate
//! only ever sums it.

use std::borrow::Borrow;
use std::cmp::Ordering;
use std::path::{Path, PathBuf};

use anyhow::anyhow;
use serde::Serialize;

use crate::models::enums::usage_group::UsageGroup;
use crate::models::TokenTotals;
use crate::sessions::{RateLimitInfo, SessionRecord};
use crate::store::{append_jsonl, read_jsonl};

// ---------------------------------------------------------------------
// Rate-limit snapshot history
// ---------------------------------------------------------------------

const DEFAULT_HISTORY_LIMIT: usize = 200;

pub fn rate_limit_file(state_dir: &Path) -> PathBuf {
    state_dir.join("rate-limit.jsonl")
}

pub fn append_rate_limit(state_dir: &Path, info: &RateLimitInfo) {
    append_jsonl(&rate_limit_file(state_dir), info);
}

/// Newest first, at most `limit` entries (0 = a sane default of 200).
pub fn read_rate_limit_history(state_dir: &Path, limit: usize) -> Vec<RateLimitInfo> {
    let limit = if limit == 0 {
        DEFAULT_HISTORY_LIMIT
    } else {
        limit
    };
    let mut entries: Vec<RateLimitInfo> = read_jsonl(&rate_limit_file(state_dir));
    entries.reverse();
    entries.truncate(limit);
    entries
}

/// The newest snapshot whose 5h window has not yet reset — what the daemon
/// can legitimately trust as the current window right after a restart.
/// `None` when there is no history, or the newest entry's window already
/// reset (or has no `five_hour` window at all).
pub fn latest_live_snapshot(state_dir: &Path, now_ms: i64) -> Option<RateLimitInfo> {
    let entries: Vec<RateLimitInfo> = read_jsonl(&rate_limit_file(state_dir));
    let latest = entries.last()?;
    let five_hour = latest.five_hour.as_ref()?;
    if five_hour.resets_at * 1000 > now_ms {
        Some(latest.clone())
    } else {
        None
    }
}

// ---------------------------------------------------------------------
// Aggregation
// ---------------------------------------------------------------------

#[derive(Serialize, Clone, Debug, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct UsageBucket {
    pub key: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub label: Option<String>,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cache_read_tokens: u64,
    pub cache_create_tokens: u64,
    pub total_tokens: u64,
    pub estimated_cost_usd: f64,
    pub sessions: u64,
    pub turns: u64,
    /// Run ids behind a `ticket` bucket (tooltip of the page), empty for the other groupings.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(optional, as = "Option<_>"))]
    pub runs: Vec<String>,
}

#[derive(Serialize, Clone, Debug)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(rename = "UsageResponse"))]
#[serde(rename_all = "camelCase")]
pub struct UsageReport {
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub from: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub to: Option<String>,
    pub group_by: String,
    pub totals: UsageBucket,
    pub buckets: Vec<UsageBucket>,
}

/// `YYYY-MM-DD` becomes `YYYY-MM-DDT00:00:00.000Z`; anything else is
/// returned trimmed as-is.
pub fn normalize_bound(raw: &str) -> String {
    let trimmed = raw.trim();
    let bytes = trimmed.as_bytes();
    let is_bare_date = bytes.len() == 10
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && bytes.iter().enumerate().all(|(i, b)| match i {
            4 | 7 => true,
            _ => b.is_ascii_digit(),
        });
    if is_bare_date {
        format!("{trimmed}T00:00:00.000Z")
    } else {
        trimmed.to_string()
    }
}

/// `from` inclusive, `to` exclusive, plain lexicographic comparison — valid
/// because `started_at` is always written by [`aidp_util::time::iso_millis`].
pub fn in_range(started_at: &str, from: Option<&str>, to: Option<&str>) -> bool {
    if let Some(f) = from {
        if started_at < f {
            return false;
        }
    }
    if let Some(t) = to {
        if started_at >= t {
            return false;
        }
    }
    true
}

impl UsageBucket {
    pub(crate) fn add_tokens(&mut self, tokens: &TokenTotals) {
        self.input_tokens += tokens.input;
        self.output_tokens += tokens.output;
        self.cache_read_tokens += tokens.cache_read;
        self.cache_create_tokens += tokens.cache_create;
        self.total_tokens += tokens.total();
    }

    /// Counts one session: its tokens, turns and recorded cost.
    pub(crate) fn add_session(&mut self, record: &SessionRecord) {
        self.add_tokens(&record.usage.unwrap_or_default());
        self.sessions += 1;
        self.turns += u64::from(record.turns);
        self.estimated_cost_usd += record.cost_usd.unwrap_or(0.0);
    }
}

/// Report order of `(total tokens, key)`: the biggest total first, then by key.
pub(crate) fn by_total(left: (u64, &str), right: (u64, &str)) -> Ordering {
    right.0.cmp(&left.0).then_with(|| left.1.cmp(right.1))
}

fn bucket_key(record: &SessionRecord, group: UsageGroup) -> (String, Option<String>) {
    match group {
        UsageGroup::Day => {
            let day = record
                .started_at
                .get(..10)
                .unwrap_or(record.started_at.as_str());
            (day.to_string(), None)
        }
        UsageGroup::Project => (record.project_id.clone(), Some(record.project_name.clone())),
        UsageGroup::Template => (
            record
                .template_id
                .clone()
                .unwrap_or_else(|| "none".to_string()),
            None,
        ),
        UsageGroup::Origin => (record.origin.kind.clone(), None),
    }
}

pub fn aggregate<I>(
    records: I,
    from: Option<&str>,
    to: Option<&str>,
    group_by: &str,
) -> anyhow::Result<UsageReport>
where
    I: IntoIterator,
    I::Item: Borrow<SessionRecord>,
{
    let group = if group_by.is_empty() {
        UsageGroup::Day
    } else {
        UsageGroup::from_label(group_by).ok_or_else(|| {
            anyhow!("groupBy must be one of day|project|template|origin|ticket|model|stage|route")
        })?
    };

    let mut totals = UsageBucket {
        key: "total".to_string(),
        ..Default::default()
    };
    let mut buckets: std::collections::HashMap<String, UsageBucket> =
        std::collections::HashMap::new();

    for record in records {
        let r = record.borrow();
        if !in_range(&r.started_at, from, to) {
            continue;
        }
        totals.add_session(r);

        let (key, label) = bucket_key(r, group);
        let bucket = buckets.entry(key.clone()).or_insert_with(|| UsageBucket {
            key: key.clone(),
            label: label.clone(),
            ..Default::default()
        });
        if bucket.label.is_none() {
            bucket.label = label;
        }
        bucket.add_session(r);
    }

    let mut buckets: Vec<UsageBucket> = buckets.into_values().collect();
    if group == UsageGroup::Day {
        buckets.sort_by(|a, b| a.key.cmp(&b.key));
    } else {
        buckets.sort_by(|a, b| by_total((a.total_tokens, &a.key), (b.total_tokens, &b.key)));
    }

    Ok(UsageReport {
        from: from.map(|s| s.to_string()),
        to: to.map(|s| s.to_string()),
        group_by: group.as_str().to_string(),
        totals,
        buckets,
    })
}

#[cfg(test)]
#[path = "../tests/unit/usage_core_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "../tests/unit/usage_tests.rs"]
mod usage_tests;
