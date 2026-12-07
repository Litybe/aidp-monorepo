//! Per-subscription aggregate of the provider quota reports: Claude and Antigravity, five-hour and weekly windows.

use aidp_agents::{ProviderQuota, QuotaWindow, RateLimitWindow};
use aidp_api_types::{SubscriptionQuota, SubscriptionWindow, UsageLevel};

use crate::models::constants::subscription_quotas::{
    CRITICAL_USED_FRACTION, FIVE_HOUR_NEEDLES, SUBSCRIPTION_ANTIGRAVITY, SUBSCRIPTION_CLAUDE,
    WARN_USED_FRACTION, WEEKLY_NEEDLES,
};

const FIVE_HOUR_LABEL: &str = "5h";
const WEEKLY_LABEL: &str = "weekly";
const PERCENT: f64 = 100.0;

fn is_antigravity(quota: &ProviderQuota) -> bool {
    quota.runner == SUBSCRIPTION_ANTIGRAVITY
        || quota
            .report
            .groups
            .iter()
            .any(|group| group.name.to_lowercase().contains(SUBSCRIPTION_ANTIGRAVITY))
}

fn matches_any(window: &QuotaWindow, needles: &[&str]) -> bool {
    let name = window.window.to_lowercase();
    needles.iter().any(|needle| name.contains(needle))
}

pub fn usage_level(used: f64) -> UsageLevel {
    if used >= CRITICAL_USED_FRACTION {
        UsageLevel::Critical
    } else if used >= WARN_USED_FRACTION {
        UsageLevel::Warn
    } else {
        UsageLevel::Ok
    }
}

fn window_from_fraction(
    label: &str,
    window: &str,
    remaining_fraction: f64,
    resets_at: Option<String>,
) -> SubscriptionWindow {
    let used = (1.0 - remaining_fraction).clamp(0.0, 1.0);
    SubscriptionWindow {
        label: label.to_string(),
        window: window.to_string(),
        used_percent: (used * PERCENT).round() as u32,
        remaining_fraction,
        resets_at,
        level: usage_level(used),
    }
}

fn tightest(windows: &[&QuotaWindow], needles: &[&str]) -> Option<SubscriptionWindow> {
    let best = windows
        .iter()
        .filter(|window| matches_any(window, needles))
        .min_by(|a, b| a.remaining_fraction.total_cmp(&b.remaining_fraction))?;
    Some(window_from_fraction(
        &best.label,
        &best.window,
        best.remaining_fraction,
        best.reset_at.clone(),
    ))
}

fn antigravity(quotas: &[ProviderQuota]) -> Option<SubscriptionQuota> {
    let sources: Vec<_> = quotas
        .iter()
        .filter(|quota| is_antigravity(quota))
        .collect();
    if sources.is_empty() {
        return None;
    }
    let windows: Vec<_> = sources
        .iter()
        .flat_map(|quota| &quota.report.groups)
        .flat_map(|group| &group.windows)
        .filter(|window| window.remaining_fraction.is_finite())
        .collect();
    let five_hour = tightest(&windows, &FIVE_HOUR_NEEDLES);
    let weekly = tightest(&windows, &WEEKLY_NEEDLES);
    let error = if five_hour.is_none() && weekly.is_none() {
        sources.iter().find_map(|quota| quota.report.error.clone())
    } else {
        None
    };
    Some(SubscriptionQuota {
        subscription: SUBSCRIPTION_ANTIGRAVITY.to_string(),
        five_hour,
        weekly,
        error,
    })
}

fn claude_window(label: &str, window: &RateLimitWindow) -> Option<SubscriptionWindow> {
    let resets_at = chrono::DateTime::from_timestamp(window.resets_at, 0)
        .map(|instant| instant.to_rfc3339_opts(chrono::SecondsFormat::Secs, true));
    window
        .utilization
        .is_finite()
        .then(|| window_from_fraction(label, label, 1.0 - window.utilization, resets_at))
}

fn claude(quotas: &[ProviderQuota]) -> Option<SubscriptionQuota> {
    let subscription = quotas
        .iter()
        .find_map(|quota| quota.report.subscription.as_ref())?;
    Some(SubscriptionQuota {
        subscription: SUBSCRIPTION_CLAUDE.to_string(),
        five_hour: subscription
            .five_hour
            .as_ref()
            .and_then(|window| claude_window(FIVE_HOUR_LABEL, window)),
        weekly: subscription
            .seven_day
            .as_ref()
            .and_then(|window| claude_window(WEEKLY_LABEL, window)),
        error: None,
    })
}

/// The Claude and Antigravity aggregates of already de-duplicated quota entries; absent plans are omitted.
pub fn subscription_quotas(quotas: &[ProviderQuota]) -> Vec<SubscriptionQuota> {
    [claude(quotas), antigravity(quotas)]
        .into_iter()
        .flatten()
        .collect()
}

#[cfg(test)]
#[path = "../tests/unit/subscription_quotas_tests.rs"]
mod tests;
