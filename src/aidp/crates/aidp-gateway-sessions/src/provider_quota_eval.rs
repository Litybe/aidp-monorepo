//! Normalizes provider quota reports (subscription windows, model-family groups, monthly caps)
//! into per-provider routing and dispatcher signals.

use aidp_agents::{
    ProviderEntry, ProviderQuota, ProviderRunner, ProvidersConfig, QuotaUsage, QuotaWindow,
    RateLimitWindow, RateWindowSignal,
};

use crate::models::constants::quota_eval::{
    DEFAULT_FIVE_HOUR_SECS, DEFAULT_MONTHLY_SECS, DEFAULT_SEVEN_DAY_SECS, FIVE_HOUR_NEEDLES,
    HERMES_PROVIDER_FLAG, HERMES_PROVIDER_FLAG_PREFIX, MILLIS_PER_SECOND, MODEL_FAMILY_TOKENS,
    SUBSCRIPTION_STATUS_ALLOWED, WEEKLY_NEEDLES, WINDOW_MONTHLY,
};
use crate::models::evaluated_provider_quota::EvaluatedProviderQuota;
use crate::models::RateLimitInfo;

/// Extracts the value of `--provider` (or `--provider=`) from fixed entry arguments.
pub fn hermes_provider_flag(args: &[String]) -> Option<&str> {
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        if arg == HERMES_PROVIDER_FLAG {
            return iter.next().map(String::as_str);
        }
        if let Some(value) = arg.strip_prefix(HERMES_PROVIDER_FLAG_PREFIX) {
            return Some(value);
        }
    }
    None
}

/// All provider ids covered by `quota`: the reported id plus any Hermes alias sharing the same
/// `--provider` backend when deduplicated during probing.
fn covered_providers(config: &ProvidersConfig, quota: &ProviderQuota) -> Vec<String> {
    let mut targets = vec![quota.provider.clone()];
    if config.runner_of(&quota.provider) != Some(ProviderRunner::Hermes) {
        return targets;
    }
    let Some(flag) = config
        .entries
        .get(&quota.provider)
        .and_then(|entry| hermes_provider_flag(&entry.args))
    else {
        return targets;
    };
    for (id, entry) in &config.entries {
        if id != &quota.provider
            && config.runner_of(id) == Some(ProviderRunner::Hermes)
            && hermes_provider_flag(&entry.args)
                .is_some_and(|other| other.eq_ignore_ascii_case(flag))
        {
            targets.push(id.clone());
        }
    }
    targets
}

/// Model family tokens referenced by the configured models or catalog of `entry`.
fn configured_families(entry: Option<&ProviderEntry>) -> Vec<&'static str> {
    let Some(entry) = entry else {
        return Vec::new();
    };
    let mut families = Vec::new();
    let names = entry
        .models
        .values()
        .map(String::as_str)
        .chain(entry.catalog.iter().map(|choice| choice.id.as_str()));
    for name in names {
        let lowered = name.to_ascii_lowercase();
        for token in MODEL_FAMILY_TOKENS {
            if lowered.contains(token) && !families.contains(&token) {
                families.push(token);
            }
        }
    }
    families
}

fn matches_family(window: &QuotaWindow, families: &[&str]) -> bool {
    let window_name = window.window.to_ascii_lowercase();
    let label = window.label.to_ascii_lowercase();
    families
        .iter()
        .any(|family| window_name.contains(family) || label.contains(family))
}

fn matches_needles(window: &QuotaWindow, needles: &[&str]) -> bool {
    let name = window.window.to_ascii_lowercase();
    let label = window.label.to_ascii_lowercase();
    needles
        .iter()
        .any(|needle| name.contains(needle) || label.contains(needle))
}

fn parse_reset_secs(reset_at: Option<&str>) -> Option<i64> {
    reset_at
        .and_then(|value| chrono::DateTime::parse_from_rfc3339(value.trim()).ok())
        .map(|instant| instant.timestamp())
}

fn to_rate_window(
    window: &QuotaWindow,
    observed_at_ms: i64,
    default_span_secs: i64,
) -> RateLimitWindow {
    let utilization = (1.0 - window.remaining_fraction).clamp(0.0, 1.0);
    let resets_at = parse_reset_secs(window.reset_at.as_deref())
        .unwrap_or_else(|| observed_at_ms / MILLIS_PER_SECOND + default_span_secs);
    RateLimitWindow {
        utilization,
        resets_at,
    }
}

fn tightest_window(
    windows: &[&QuotaWindow],
    needles: &[&str],
    observed_at_ms: i64,
    default_span_secs: i64,
) -> Option<RateLimitWindow> {
    let best = windows
        .iter()
        .filter(|window| matches_needles(window, needles))
        .min_by(|a, b| a.remaining_fraction.total_cmp(&b.remaining_fraction))?;
    Some(to_rate_window(best, observed_at_ms, default_span_secs))
}

fn group_rate_limit(
    quota: &ProviderQuota,
    entry: Option<&ProviderEntry>,
    observed_at_ms: i64,
) -> Option<RateLimitInfo> {
    let all: Vec<&QuotaWindow> = quota
        .report
        .groups
        .iter()
        .flat_map(|group| &group.windows)
        .filter(|window| window.remaining_fraction.is_finite())
        .collect();
    if all.is_empty() {
        return None;
    }
    let families = configured_families(entry);
    let filtered: Vec<&QuotaWindow> = if families.is_empty() {
        Vec::new()
    } else {
        all.iter()
            .copied()
            .filter(|window| matches_family(window, &families))
            .collect()
    };
    let pool = if filtered.is_empty() { &all } else { &filtered };
    let five_hour = tightest_window(
        pool,
        &FIVE_HOUR_NEEDLES,
        observed_at_ms,
        DEFAULT_FIVE_HOUR_SECS,
    );
    let seven_day = tightest_window(
        pool,
        &WEEKLY_NEEDLES,
        observed_at_ms,
        DEFAULT_SEVEN_DAY_SECS,
    );
    if five_hour.is_none() && seven_day.is_none() {
        return None;
    }
    Some(RateLimitInfo {
        status: SUBSCRIPTION_STATUS_ALLOWED.to_string(),
        is_using_overage: false,
        five_hour,
        seven_day,
        observed_at: observed_at_ms,
    })
}

fn monthly_cap_signal(usage: &QuotaUsage, observed_at_ms: i64) -> Option<RateWindowSignal> {
    let request_ratio = usage
        .request_cap
        .filter(|&cap| cap > 0)
        .map(|cap| usage.requests as f64 / cap as f64);
    let token_ratio = usage
        .token_cap
        .filter(|&cap| cap > 0)
        .map(|cap| usage.tokens as f64 / cap as f64);
    let utilization = match (request_ratio, token_ratio) {
        (Some(a), Some(b)) => a.max(b),
        (Some(a), None) => a,
        (None, Some(b)) => b,
        (None, None) => return None,
    };
    let resets_at_ms = parse_reset_secs(usage.reset_at.as_deref())
        .map(|secs| secs.saturating_mul(MILLIS_PER_SECOND))
        .unwrap_or_else(|| observed_at_ms.saturating_add(DEFAULT_MONTHLY_SECS * MILLIS_PER_SECOND));
    Some(RateWindowSignal {
        name: WINDOW_MONTHLY.to_string(),
        utilization,
        resets_at_ms,
    })
}

/// Converts every non-errored [`ProviderQuota`] report into per-provider snapshots.
pub fn evaluate_provider_quotas(
    config: &ProvidersConfig,
    quotas: &[ProviderQuota],
    observed_at_ms: i64,
) -> Vec<EvaluatedProviderQuota> {
    let mut evaluated = Vec::new();
    for quota in quotas {
        if quota.report.error.is_some() {
            continue;
        }
        let monthly_cap = quota
            .report
            .usage
            .as_ref()
            .and_then(|usage| monthly_cap_signal(usage, observed_at_ms));
        for provider_id in covered_providers(config, quota) {
            let entry = config.entries.get(&provider_id);
            let (rate_limit, shared_subscription) = match &quota.report.subscription {
                Some(subscription) => (
                    Some(RateLimitInfo {
                        status: SUBSCRIPTION_STATUS_ALLOWED.to_string(),
                        is_using_overage: false,
                        five_hour: subscription.five_hour.clone(),
                        seven_day: subscription.seven_day.clone(),
                        observed_at: observed_at_ms,
                    }),
                    true,
                ),
                None => (group_rate_limit(quota, entry, observed_at_ms), false),
            };
            evaluated.push(EvaluatedProviderQuota {
                provider: provider_id,
                rate_limit,
                monthly_cap: monthly_cap.clone(),
                shared_subscription,
            });
        }
    }
    evaluated
}

#[cfg(test)]
#[path = "../tests/unit/provider_quota_eval_tests.rs"]
mod tests;
