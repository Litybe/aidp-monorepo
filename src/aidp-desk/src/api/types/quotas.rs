//! `GET /api/usage/provider-quotas`: per-provider quota windows and monthly usage.
use serde::Deserialize;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct QuotaWindow {
    pub id: String,
    pub label: String,
    pub window: String,
    /// 0..1 left in the window.
    pub remaining_fraction: f64,
    /// RFC 3339.
    pub reset_at: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct QuotaGroup {
    pub name: String,
    pub windows: Vec<QuotaWindow>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct QuotaUsage {
    pub period: String,
    pub requests: u64,
    pub tokens: u64,
    pub reset_at: Option<String>,
    pub request_cap: Option<u64>,
    pub token_cap: Option<u64>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ProviderQuota {
    pub provider: String,
    pub runner: String,
    pub groups: Vec<QuotaGroup>,
    pub usage: Option<QuotaUsage>,
    pub error: Option<String>,
    pub fetched_at: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UsageLevel {
    #[default]
    Ok,
    Warn,
    Critical,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SubscriptionWindow {
    pub label: String,
    pub window: String,
    pub used_percent: u32,
    pub remaining_fraction: f64,
    /// RFC 3339.
    pub resets_at: Option<String>,
    pub level: UsageLevel,
}

/// One plan aggregated by the daemon (`claude`, `antigravity`).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SubscriptionQuota {
    pub subscription: String,
    pub five_hour: Option<SubscriptionWindow>,
    pub weekly: Option<SubscriptionWindow>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ProviderQuotas {
    pub providers: Vec<ProviderQuota>,
    pub subscriptions: Vec<SubscriptionQuota>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_provider_quotas() {
        let q: ProviderQuotas = serde_json::from_str(
            r#"{"providers":[{"provider":"antigravity","runner":"antigravity",
            "groups":[{"name":"Gemini","windows":[{"id":"a","label":"Pro","window":"5h",
            "remainingFraction":0.25,"resetAt":"2026-12-02T10:00:00Z"},
            {"id":"b","label":"Flash","window":"7d","remainingFraction":1.0,"resetAt":null}]}],
            "usage":{"period":"month","requests":12,"tokens":3400,"resetAt":null,
            "requestCap":null,"tokenCap":null},"error":null,"fetchedAt":"2026-12-02T09:00:00Z"}],
            "subscriptions":[{"subscription":"antigravity","fiveHour":{"label":"Pro","window":"5h",
            "usedPercent":75,"remainingFraction":0.25,"resetsAt":null,"level":"warn"},
            "weekly":null,"error":null}]}"#,
        )
        .unwrap();
        let s = &q.subscriptions[0];
        assert_eq!(s.five_hour.as_ref().unwrap().level, UsageLevel::Warn);
        assert!(s.weekly.is_none());
        let p = &q.providers[0];
        assert_eq!(p.groups[0].windows[0].remaining_fraction, 0.25);
        assert!(p.groups[0].windows[1].reset_at.is_none());
        assert_eq!(p.usage.as_ref().unwrap().tokens, 3400);
    }
}
