use aidp_api_types::UsageLevel;
use serde::{Deserialize, Serialize};

use super::enums::provider_runner::ProviderRunner;
use super::quota_subscription::QuotaSubscription;

/// One quota window of a provider, e.g. its five-hour limit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuotaWindow {
    pub id: String,
    pub label: String,
    pub window: String,
    pub remaining_fraction: f64,
    pub level: UsageLevel,
    /// RFC 3339 instant the window resets; `None` when the provider reports none.
    pub reset_at: Option<String>,
}

/// A named set of quota windows, e.g. the models sharing one limit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QuotaGroup {
    pub name: String,
    pub windows: Vec<QuotaWindow>,
}

/// Month-to-date consumption of a provider, with its caps when it has any.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuotaUsage {
    pub period: String,
    pub requests: u64,
    pub tokens: u64,
    pub reset_at: Option<String>,
    pub request_cap: Option<u64>,
    pub token_cap: Option<u64>,
}

/// What a provider reports about its quota; `error` is set when it could not be read.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct QuotaReport {
    pub groups: Vec<QuotaGroup>,
    pub usage: Option<QuotaUsage>,
    pub error: Option<String>,
    /// The Claude subscription windows when the provider reads them; the gateway feeds its rate-limit snapshot from it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subscription: Option<QuotaSubscription>,
}

impl QuotaReport {
    /// A report that only carries why the quota could not be read.
    pub fn failed(message: impl Into<String>) -> Self {
        Self {
            error: Some(message.into()),
            ..Self::default()
        }
    }
}

/// One entry of the provider quota listing: a provider's report with its id, runner and read time.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderQuota {
    pub provider: String,
    pub runner: ProviderRunner,
    #[serde(flatten)]
    pub report: QuotaReport,
    pub fetched_at: String,
}

/// An RFC 3339 reset time as given; `None` when unparsable or at or before the epoch.
pub fn parse_reset_time(text: &str) -> Option<String> {
    let instant = chrono::DateTime::parse_from_rfc3339(text.trim()).ok()?;
    (instant.timestamp() > 0).then(|| text.trim().to_string())
}
