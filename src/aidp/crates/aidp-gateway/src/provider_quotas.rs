//! `GET /api/usage/provider-quotas`: the quota of every provider with a source, cached 60 s.
//! A report that carries a subscription snapshot feeds the rate-limit snapshot the dispatcher routes on.

use aidp_gateway_base::swr_cache::SwrCache;
use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use aidp_agents::{
    AgentProvider, ProviderQuota, ProviderRunner, ProvidersConfig, QuotaReport, QuotaSubscription,
};

use aidp_gateway_sessions::builtin_providers::{builtin_providers, production_runner};
use aidp_gateway_sessions::provider_quota_eval::quota_account;

const CACHE_TTL: Duration = Duration::from_secs(60);
/// The oldest value a screen is answered at once while the daemon reads a new one.
const STALE_LIMIT: Duration = Duration::from_secs(300);
const BASE_URL_ENV: &str = "ANTHROPIC_BASE_URL";
const SUBSCRIPTION_STATUS: &str = "allowed";
const ERROR_STALE_QUOTA: &str = "quota refresh failed";

fn cache() -> &'static SwrCache<String, Option<ProviderQuota>> {
    static CACHE: OnceLock<SwrCache<String, Option<ProviderQuota>>> = OnceLock::new();
    CACHE.get_or_init(|| SwrCache::new(CACHE_TTL))
}

/// Per account, the first provider (in id order) that reads it: ids on one account share a
/// subscription, so only one is queried. Other ids each have their own source.
fn distinct_sources(
    all: &BTreeMap<String, Arc<dyn AgentProvider>>,
) -> Vec<(&String, &Arc<dyn AgentProvider>)> {
    let mut seen = std::collections::HashSet::new();
    all.iter()
        .filter(|(_, provider)| {
            quota_account(provider.as_ref()).is_none_or(|account| seen.insert(account))
        })
        .collect()
}

/// The quota entries of every configured provider that has a source, queried concurrently.
/// `known` is the last subscription usage held (see `AgentProvider::quota`).
pub fn provider_quotas(
    config: &ProvidersConfig,
    known: Option<&QuotaSubscription>,
) -> Vec<ProviderQuota> {
    collect_provider_quotas(config, known, None, false)
}

/// [`provider_quotas`] for the screens, which must not wait for a provider CLI: an expired value is
/// answered at once and read again in the background. The dispatcher stamps what it reads, so it waits.
pub fn shown_provider_quotas(
    config: &ProvidersConfig,
    known: Option<&QuotaSubscription>,
) -> Vec<ProviderQuota> {
    collect_provider_quotas(config, known, None, true)
}

/// Re-reads every provider quota source now, whatever `CACHE_TTL` says. Only a read that began
/// after this call is shared: an older one may carry the values from before a reset.
pub fn refresh_provider_quotas(
    config: &ProvidersConfig,
    known: Option<&QuotaSubscription>,
) -> Vec<ProviderQuota> {
    collect_provider_quotas(config, known, Some(Instant::now()), false)
}

fn collect_provider_quotas(
    config: &ProvidersConfig,
    known: Option<&QuotaSubscription>,
    newer_than: Option<Instant>,
    stale_ok: bool,
) -> Vec<ProviderQuota> {
    let all = builtin_providers(production_runner(), config);
    let providers = distinct_sources(&all);
    std::thread::scope(|scope| {
        let handles: Vec<_> = providers
            .iter()
            .map(|(id, provider)| {
                (
                    id,
                    scope.spawn(move || {
                        if stale_ok {
                            shown_quota(config, id, provider, known)
                        } else {
                            cached_quota(config, id, provider, known, newer_than)
                        }
                    }),
                )
            })
            .collect();
        handles
            .into_iter()
            .filter_map(|(id, handle)| match handle.join() {
                Ok(quota) => quota,
                Err(_) => Some(failed_quota(config, id, "quota read panicked")),
            })
            .collect()
    })
}

/// The rate-limit snapshot of the first report that carries a subscription, observed at `observed_at` ms.
pub fn subscription_snapshot(
    quotas: &[ProviderQuota],
    observed_at: i64,
) -> Option<aidp_gateway_base::models::rate_limit_info::RateLimitInfo> {
    let subscription = quotas
        .iter()
        .filter(|quota| quota.report.error.is_none())
        .find_map(|quota| quota.report.subscription.clone())?;
    Some(aidp_gateway_base::models::rate_limit_info::RateLimitInfo {
        status: SUBSCRIPTION_STATUS.to_string(),
        is_using_overage: false,
        five_hour: subscription.five_hour,
        seven_day: subscription.seven_day,
        observed_at,
    })
}

fn failed_quota(config: &ProvidersConfig, id: &str, message: &str) -> ProviderQuota {
    ProviderQuota {
        provider: id.to_string(),
        runner: config.runner_of(id).unwrap_or(ProviderRunner::Claude),
        report: QuotaReport::failed(message),
        fetched_at: aidp_util::time::iso_millis(chrono::Utc::now()),
    }
}

/// The id with what its source reads (base URL, program), so a config change is not served stale.
fn cache_key(config: &ProvidersConfig, id: &str) -> String {
    let entry = config.entries.get(id);
    let base = entry.and_then(|entry| entry.env.get(BASE_URL_ENV));
    let program = entry.and_then(|entry| entry.program.as_ref());
    format!(
        "{id}|{}|{}",
        base.map_or("", String::as_str),
        program.map_or("", String::as_str)
    )
}

fn has_data(quota: &ProviderQuota) -> bool {
    quota
        .report
        .groups
        .iter()
        .any(|group| !group.windows.is_empty())
        || quota.report.usage.is_some()
        || quota.report.subscription.is_some()
}

/// Keeps the last quota with data when a refresh fails, preserving `fetched_at` and surfacing the error.
fn keep_last_known(
    previous: Option<ProviderQuota>,
    fetched: Option<ProviderQuota>,
) -> Option<ProviderQuota> {
    if fetched.as_ref().is_some_and(has_data) {
        return fetched;
    }
    if let Some(mut previous) = previous.filter(has_data) {
        previous.report.error = Some(
            fetched
                .and_then(|quota| quota.report.error)
                .unwrap_or_else(|| ERROR_STALE_QUOTA.to_string()),
        );
        return Some(previous);
    }
    fetched
}

fn cached_quota(
    config: &ProvidersConfig,
    id: &str,
    provider: &Arc<dyn AgentProvider>,
    known: Option<&QuotaSubscription>,
    newer_than: Option<Instant>,
) -> Option<ProviderQuota> {
    let key = cache_key(config, id);
    cached_quota_for_key(&key, newer_than, || {
        fetch_quota(config, id, provider.as_ref(), known)
    })
}

fn shown_quota(
    config: &ProvidersConfig,
    id: &str,
    provider: &Arc<dyn AgentProvider>,
    known: Option<&QuotaSubscription>,
) -> Option<ProviderQuota> {
    let (config, id, provider) = (config.clone(), id.to_string(), Arc::clone(provider));
    let known = known.cloned();
    shown_quota_for_key(cache_key(&config, &id), move || {
        fetch_quota(&config, &id, provider.as_ref(), known.as_ref())
    })
}

/// The value of `key` younger than `STALE_LIMIT` at once, `fetch` running behind it when it has
/// expired; otherwise the caller waits for `fetch`.
fn shown_quota_for_key(
    key: String,
    fetch: impl FnOnce() -> Option<ProviderQuota> + Send + 'static,
) -> Option<ProviderQuota> {
    cache().get_within(key, STALE_LIMIT, move |previous| {
        keep_last_known(previous.flatten(), fetch())
    })
}

fn cached_quota_for_key(
    key: &str,
    newer_than: Option<Instant>,
    fetch: impl FnOnce() -> Option<ProviderQuota>,
) -> Option<ProviderQuota> {
    cache().get_since(key.to_string(), newer_than, |previous| {
        keep_last_known(previous.flatten(), fetch())
    })
}

fn fetch_quota(
    config: &ProvidersConfig,
    id: &str,
    provider: &dyn AgentProvider,
    known: Option<&QuotaSubscription>,
) -> Option<ProviderQuota> {
    let runner = config.runner_of(id)?;
    let report = provider.quota(known)?;
    Some(ProviderQuota {
        provider: id.to_string(),
        runner,
        report,
        fetched_at: aidp_util::time::iso_millis(chrono::Utc::now()),
    })
}

#[cfg(test)]
#[path = "../tests/unit/provider_quotas_tests.rs"]
mod tests;
