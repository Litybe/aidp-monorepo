//! `GET /api/usage/provider-quotas`: the quota of every provider with a source, cached 60 s.
//! A report that carries a subscription snapshot feeds the rate-limit snapshot the dispatcher routes on.

use crate::models::constants::http_status::{STATUS_FORBIDDEN, STATUS_UNAUTHORIZED};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use aidp_agents::{
    AgentProvider, ProviderEntry, ProviderQuota, ProviderRunner, ProvidersConfig, QuotaReport,
    QuotaSubscription, QuotaUsage,
};
use serde_json::Value;

use crate::builtin_providers::{builtin_providers, production_runner};

const CACHE_TTL: Duration = Duration::from_secs(60);
/// The oldest value a screen is answered at once while the daemon reads a new one.
const STALE_LIMIT: Duration = Duration::from_secs(300);
const HTTP_TIMEOUT: Duration = Duration::from_secs(5);
const BASE_URL_ENV: &str = "ANTHROPIC_BASE_URL";
const KEY_ENVS: [&str; 2] = ["ANTHROPIC_AUTH_TOKEN", "ANTHROPIC_API_KEY"];
const USAGE_PATH: &str = "/v1/usage";
const SUBSCRIPTION_STATUS: &str = "allowed";
const PROVIDER_FLAG: &str = "--provider";
const PROVIDER_FLAG_PREFIX: &str = "--provider=";
const ERROR_NO_KEY: &str = "no API key resolved for the gateway";
const ERROR_PANICKED: &str = "quota read panicked";
const ERROR_REFUSED: &str = "usage refused: the gateway needs its unified API key";
const ERROR_STALE_QUOTA: &str = "quota refresh failed";

type Cache = Mutex<HashMap<String, (Instant, Option<ProviderQuota>)>>;
type Flights = Mutex<HashMap<String, Arc<Mutex<()>>>>;

fn cache() -> &'static Cache {
    static CACHE: std::sync::OnceLock<Cache> = std::sync::OnceLock::new();
    CACHE.get_or_init(Cache::default)
}

fn flights() -> &'static Flights {
    static FLIGHTS: std::sync::OnceLock<Flights> = std::sync::OnceLock::new();
    FLIGHTS.get_or_init(Flights::default)
}

fn locked<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// The `--provider` value of an entry's fixed arguments.
fn provider_flag(args: &[String]) -> Option<&str> {
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        if arg == PROVIDER_FLAG {
            return iter.next().map(String::as_str);
        }
        if let Some(value) = arg.strip_prefix(PROVIDER_FLAG_PREFIX) {
            return Some(value);
        }
    }
    None
}

/// Per account, the first id (in order) that reads it: Hermes profiles on one `--provider` share a
/// subscription, so only one is queried. Other ids each have their own source.
fn distinct_sources<'a>(
    config: &ProvidersConfig,
    ids: impl Iterator<Item = &'a String>,
) -> Vec<&'a String> {
    let mut seen = std::collections::HashSet::new();
    ids.filter(|id| {
        let entry = config.entries.get(id.as_str());
        let shared = (config.runner_of(id) == Some(ProviderRunner::Hermes))
            .then(|| entry.and_then(|entry| provider_flag(&entry.args)))
            .flatten();
        shared.is_none_or(|flag| seen.insert(flag))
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
    let providers: Vec<_> = distinct_sources(config, all.keys())
        .into_iter()
        .filter_map(|id| all.get_key_value(id))
        .collect();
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
                Err(_) => Some(failed_quota(config, id, ERROR_PANICKED)),
            })
            .collect()
    })
}

/// The rate-limit snapshot of the first report that carries a subscription, observed at `observed_at` ms.
pub fn subscription_snapshot(
    quotas: &[ProviderQuota],
    observed_at: i64,
) -> Option<crate::sessions::RateLimitInfo> {
    let subscription = quotas
        .iter()
        .filter(|quota| quota.report.error.is_none())
        .find_map(|quota| quota.report.subscription.clone())?;
    Some(crate::sessions::RateLimitInfo {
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
        runner: config
            .runner_of(id)
            .map(|runner| runner.as_str().to_string())
            .unwrap_or_default(),
        report: QuotaReport::failed(message),
        fetched_at: chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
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

/// The cached read of `key` when it began later than `newer_than`, or than `CACHE_TTL` without one.
fn fresh(key: &str, newer_than: Option<Instant>) -> Option<Option<ProviderQuota>> {
    let guard = locked(cache());
    let (at, quota) = guard.get(key)?;
    newer_than
        .map_or(at.elapsed() < CACHE_TTL, |asked| *at > asked)
        .then(|| quota.clone())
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
    let stale = locked(cache())
        .get(&key)
        .filter(|(at, _)| (CACHE_TTL..STALE_LIMIT).contains(&at.elapsed()))
        .map(|(_, quota)| quota.clone());
    let Some(quota) = stale else {
        return cached_quota_for_key(&key, None, fetch);
    };
    let idle = locked(flights())
        .entry(key.clone())
        .or_default()
        .try_lock()
        .is_ok();
    if idle {
        let _ = std::thread::Builder::new().spawn(move || cached_quota_for_key(&key, None, fetch));
    }
    quota
}

fn cached_quota_for_key(
    key: &str,
    newer_than: Option<Instant>,
    fetch: impl FnOnce() -> Option<ProviderQuota>,
) -> Option<ProviderQuota> {
    if let Some(quota) = fresh(key, newer_than) {
        return quota;
    }
    let flight = Arc::clone(locked(flights()).entry(key.to_string()).or_default());
    let _in_flight = locked(&flight);
    if let Some(quota) = fresh(key, newer_than) {
        return quota;
    }
    let started = Instant::now();
    let fetched = fetch();
    let mut guard = locked(cache());
    let previous = guard.get(key).and_then(|(_, quota)| quota.clone());
    let quota = keep_last_known(previous, fetched);
    guard.insert(key.to_string(), (started, quota.clone()));
    quota
}

fn fetch_quota(
    config: &ProvidersConfig,
    id: &str,
    provider: &dyn AgentProvider,
    known: Option<&QuotaSubscription>,
) -> Option<ProviderQuota> {
    let runner = config.runner_of(id)?;
    let report = match provider.quota(known) {
        Some(report) => report,
        None if runner == ProviderRunner::Claude => free_llm_report(id, config.entries.get(id)?)?,
        None => return None,
    };
    Some(ProviderQuota {
        provider: id.to_string(),
        runner: runner.as_str().to_string(),
        report,
        fetched_at: chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
    })
}

/// The FreeLLMAPI usage behind a claude-runner entry whose `ANTHROPIC_BASE_URL` serves `/v1/usage`;
/// `None` when the entry has no base URL or the server has no such route.
fn free_llm_report(id: &str, entry: &ProviderEntry) -> Option<QuotaReport> {
    let env = entry.resolved_env(id, |name| std::env::var(name).ok());
    let base = entry.env.get(BASE_URL_ENV)?.trim_end_matches('/');
    let key = env
        .ok()
        .and_then(|env| KEY_ENVS.iter().find_map(|name| env.get(*name).cloned()));
    let Some(key) = key else {
        return Some(QuotaReport::failed(ERROR_NO_KEY));
    };
    let agent = ureq::AgentBuilder::new()
        .timeout(HTTP_TIMEOUT)
        .redirects(0)
        .build();
    match agent
        .get(&format!("{base}{USAGE_PATH}"))
        .set("Authorization", &format!("Bearer {key}"))
        .call()
    {
        Ok(response) => {
            let body: Value = response.into_json().ok()?;
            map_free_usage(&body).map(|usage| QuotaReport {
                usage: Some(usage),
                ..QuotaReport::default()
            })
        }
        Err(ureq::Error::Status(STATUS_UNAUTHORIZED | STATUS_FORBIDDEN, _)) => {
            Some(QuotaReport::failed(ERROR_REFUSED))
        }
        Err(_) => None,
    }
}

/// Maps a FreeLLMAPI `/v1/usage` body; `None` without a `month`. A cap is the sum of the keys'
/// caps, `None` as soon as one key has none (unlimited).
pub fn map_free_usage(body: &Value) -> Option<QuotaUsage> {
    let period = body.get("month")?.as_str()?.to_string();
    let keys = body.get("byKey").and_then(Value::as_array);
    let cap = |field: &str| {
        let caps: Option<Vec<u64>> = keys?.iter().map(|key| key[field].as_u64()).collect();
        caps.filter(|caps| !caps.is_empty())
            .map(|caps| caps.into_iter().fold(0u64, u64::saturating_add))
    };
    Some(QuotaUsage {
        period,
        requests: body["requests"].as_u64().unwrap_or_default(),
        tokens: body["tokens"].as_u64().unwrap_or_default(),
        reset_at: body["resetsAt"]
            .as_str()
            .and_then(aidp_agents::parse_reset_time),
        request_cap: cap("requestCap"),
        token_cap: cap("tokenCap"),
    })
}

#[cfg(test)]
#[path = "../tests/unit/provider_quotas_tests.rs"]
mod tests;
