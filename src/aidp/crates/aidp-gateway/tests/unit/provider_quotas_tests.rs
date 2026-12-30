use serde_json::json;

use super::map_free_usage;

#[test]
fn free_usage_maps_month_totals_and_unlimited_caps() {
    let usage = map_free_usage(&json!({
        "object": "usage", "month": "2026-12", "resetsAt": "2027-01-01T00:00:00.000Z",
        "requests": 14, "tokens": 56697,
        "byKey": [
            {"requests": 4, "tokens": 10, "requestCap": null, "tokenCap": null},
            {"requests": 10, "tokens": 20, "requestCap": 100, "tokenCap": null}
        ]
    }))
    .expect("usage");
    assert_eq!(usage.period, "2026-12");
    assert_eq!(usage.requests, 14);
    assert_eq!(usage.tokens, 56697);
    assert_eq!(usage.reset_at.as_deref(), Some("2027-01-01T00:00:00.000Z"));
    assert_eq!(usage.request_cap, None);
    assert_eq!(usage.token_cap, None);
}

#[test]
fn free_usage_sums_caps_when_every_key_has_one() {
    let usage = map_free_usage(&json!({
        "month": "2026-12", "requests": 1, "tokens": 2,
        "byKey": [{"requestCap": 100, "tokenCap": 5}, {"requestCap": 50, "tokenCap": 7}]
    }))
    .expect("usage");
    assert_eq!(usage.request_cap, Some(150));
    assert_eq!(usage.token_cap, Some(12));
}

#[test]
fn body_without_month_is_not_usage() {
    assert_eq!(map_free_usage(&json!({"error": "not found"})), None);
}

#[test]
fn a_report_with_a_subscription_becomes_a_rate_limit_snapshot() {
    let window = aidp_agents::RateLimitWindow {
        utilization: 0.66,
        resets_at: 10,
    };
    let quota = |subscription| aidp_agents::ProviderQuota {
        provider: "p".to_string(),
        runner: "hermes".to_string(),
        report: aidp_agents::QuotaReport {
            subscription,
            ..Default::default()
        },
        fetched_at: String::new(),
    };
    let quotas = [
        quota(None),
        quota(Some(aidp_agents::QuotaSubscription {
            five_hour: Some(window.clone()),
            seven_day: None,
        })),
    ];
    let info = super::subscription_snapshot(&quotas, 7).expect("snapshot");
    assert_eq!(info.five_hour, Some(window));
    assert_eq!(info.observed_at, 7);
    assert!(super::subscription_snapshot(&quotas[..1], 7).is_none());
}

#[test]
fn hermes_profiles_on_one_account_are_queried_once() {
    let config: aidp_agents::ProvidersConfig = serde_json::from_value(json!({
            "agy": {"runner": "antigravity"},
            "hermes": {"runner": "hermes"},
            "hermes-agy": {"runner": "hermes", "args": ["--profile=a", "--provider", "antigravity"]},
            "hermes-art-agy": {"runner": "hermes", "args": ["--profile=b", "--provider=antigravity"]},
            "hermes-art-claude": {"runner": "hermes", "args": ["--provider", "anthropic"]},
            "hermes-claude": {"runner": "hermes", "args": ["--provider", "anthropic"]}
    }))
    .expect("config");
    let ids: Vec<String> = config.entries.keys().cloned().collect();
    let kept: Vec<&str> = super::distinct_sources(&config, ids.iter())
        .into_iter()
        .map(String::as_str)
        .collect();
    assert_eq!(kept, ["agy", "hermes", "hermes-agy", "hermes-art-claude"]);
}

const PROVIDER_ID: &str = "hermes-agy";
const RUNNER_NAME: &str = "hermes";
const GROUP_NAME: &str = "Antigravity";
const WINDOW_ID: &str = "5h";
const FETCHED_AT_FIRST: &str = "2026-12-21T10:00:00Z";
const FETCHED_AT_SECOND: &str = "2026-12-21T10:02:00Z";
const ERROR_TIMEOUT: &str = "timed out";
const ERROR_SECOND: &str = "exit 1";

fn sample_quota(remaining_fraction: f64, fetched_at: &str) -> aidp_agents::ProviderQuota {
    aidp_agents::ProviderQuota {
        provider: PROVIDER_ID.to_string(),
        runner: RUNNER_NAME.to_string(),
        report: aidp_agents::QuotaReport {
            groups: vec![aidp_agents::QuotaGroup {
                name: GROUP_NAME.to_string(),
                windows: vec![aidp_agents::QuotaWindow {
                    id: WINDOW_ID.to_string(),
                    label: WINDOW_ID.to_string(),
                    window: WINDOW_ID.to_string(),
                    remaining_fraction,
                    level: aidp_api_types::UsageLevel::of_used(1.0 - remaining_fraction),
                    reset_at: None,
                }],
            }],
            ..Default::default()
        },
        fetched_at: fetched_at.to_string(),
    }
}

fn failed_entry(message: &str) -> aidp_agents::ProviderQuota {
    aidp_agents::ProviderQuota {
        provider: PROVIDER_ID.to_string(),
        runner: RUNNER_NAME.to_string(),
        report: aidp_agents::QuotaReport::failed(message),
        fetched_at: FETCHED_AT_SECOND.to_string(),
    }
}

#[test]
fn keep_last_known_preserves_previous_on_none() {
    let previous = sample_quota(0.5, FETCHED_AT_FIRST);
    let kept = super::keep_last_known(Some(previous.clone()), None).expect("kept");
    assert_eq!(kept.report.groups, previous.report.groups);
    assert_eq!(kept.fetched_at, FETCHED_AT_FIRST);
    assert_eq!(kept.report.error.as_deref(), Some(super::ERROR_STALE_QUOTA));
}

#[test]
fn keep_last_known_preserves_previous_on_failed_report() {
    let previous = sample_quota(0.5, FETCHED_AT_FIRST);
    let kept = super::keep_last_known(Some(previous.clone()), Some(failed_entry(ERROR_TIMEOUT)))
        .expect("kept");
    assert_eq!(kept.report.groups, previous.report.groups);
    assert_eq!(kept.fetched_at, FETCHED_AT_FIRST);
    assert_eq!(kept.report.error.as_deref(), Some(ERROR_TIMEOUT));
}

#[test]
fn keep_last_known_survives_consecutive_failures() {
    let previous = sample_quota(0.5, FETCHED_AT_FIRST);
    let after_first = super::keep_last_known(Some(previous.clone()), None);
    let after_second = super::keep_last_known(after_first, Some(failed_entry(ERROR_SECOND)))
        .expect("kept after second");
    assert_eq!(after_second.report.groups, previous.report.groups);
    assert_eq!(after_second.fetched_at, FETCHED_AT_FIRST);
    assert_eq!(after_second.report.error.as_deref(), Some(ERROR_SECOND));
}

#[test]
fn keep_last_known_replaces_and_clears_error_on_good_fetch() {
    let previous = sample_quota(0.5, FETCHED_AT_FIRST);
    let errored = super::keep_last_known(Some(previous), None);
    let fresh = sample_quota(0.8, FETCHED_AT_SECOND);
    let replaced = super::keep_last_known(errored, Some(fresh.clone())).expect("replaced");
    assert_eq!(replaced.report.groups, fresh.report.groups);
    assert_eq!(replaced.fetched_at, FETCHED_AT_SECOND);
    assert_eq!(replaced.report.error, None);
}

#[test]
fn keep_last_known_returns_fetched_without_previous() {
    assert!(super::keep_last_known(None, None).is_none());
    let failed = failed_entry(ERROR_TIMEOUT);
    let kept = super::keep_last_known(None, Some(failed.clone())).expect("failed");
    assert_eq!(kept, failed);
}

#[test]
fn subscription_snapshot_ignores_errored_reports() {
    let window = aidp_agents::RateLimitWindow {
        utilization: 0.66,
        resets_at: 10,
    };
    let quota = aidp_agents::ProviderQuota {
        provider: PROVIDER_ID.to_string(),
        runner: RUNNER_NAME.to_string(),
        report: aidp_agents::QuotaReport {
            subscription: Some(aidp_agents::QuotaSubscription {
                five_hour: Some(window),
                seven_day: None,
            }),
            error: Some(ERROR_TIMEOUT.to_string()),
            ..Default::default()
        },
        fetched_at: FETCHED_AT_FIRST.to_string(),
    };
    assert!(super::subscription_snapshot(&[quota], 7).is_none());
}

#[test]
fn cached_quota_for_key_uses_cache_until_force_refresh_bypasses_ttl() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Instant;

    let key = "test-force-refresh-key";
    let calls = AtomicUsize::new(0);

    let first = super::cached_quota_for_key(key, None, || {
        calls.fetch_add(1, Ordering::SeqCst);
        Some(sample_quota(0.95, FETCHED_AT_FIRST))
    })
    .expect("first quota");
    assert_eq!(first.fetched_at, FETCHED_AT_FIRST);
    assert_eq!(calls.load(Ordering::SeqCst), 1);

    let cached = super::cached_quota_for_key(key, None, || {
        calls.fetch_add(1, Ordering::SeqCst);
        Some(sample_quota(0.10, FETCHED_AT_SECOND))
    })
    .expect("cached quota");
    assert_eq!(cached.fetched_at, FETCHED_AT_FIRST);
    assert_eq!(calls.load(Ordering::SeqCst), 1);

    let refreshed = super::cached_quota_for_key(key, Some(Instant::now()), || {
        calls.fetch_add(1, Ordering::SeqCst);
        Some(sample_quota(0.90, FETCHED_AT_SECOND))
    })
    .expect("refreshed quota");
    assert_eq!(refreshed.fetched_at, FETCHED_AT_SECOND);
    assert!((refreshed.report.groups[0].windows[0].remaining_fraction - 0.90).abs() < 1e-9);
    assert_eq!(calls.load(Ordering::SeqCst), 2);

    let after = super::cached_quota_for_key(key, None, || {
        calls.fetch_add(1, Ordering::SeqCst);
        Some(sample_quota(0.99, FETCHED_AT_FIRST))
    })
    .expect("post-refresh cached quota");
    assert_eq!(after.fetched_at, FETCHED_AT_SECOND);
    assert_eq!(calls.load(Ordering::SeqCst), 2);
}

#[test]
fn a_forced_read_shares_only_a_read_that_began_after_it_was_asked() {
    use std::time::{Duration, Instant};

    const TICK: Duration = Duration::from_millis(2);
    let key = "test-shared-refresh-key";
    let before = Instant::now();
    std::thread::sleep(TICK);
    let mut during = before;
    super::cached_quota_for_key(key, Some(before), || {
        std::thread::sleep(TICK);
        during = Instant::now();
        Some(sample_quota(0.95, FETCHED_AT_FIRST))
    });

    let shared = super::cached_quota_for_key(key, Some(before), || {
        panic!("a read that began after the request is shared")
    })
    .expect("shared quota");
    assert_eq!(shared.fetched_at, FETCHED_AT_FIRST);

    let renewed = super::cached_quota_for_key(key, Some(during), || {
        Some(sample_quota(0.10, FETCHED_AT_SECOND))
    })
    .expect("renewed quota");
    assert_eq!(renewed.fetched_at, FETCHED_AT_SECOND);
}

#[test]
fn an_expired_quota_is_shown_at_once_and_read_again_behind() {
    let key = "shown_quota_key";
    let old = sample_quota(0.8, "2026-01-01T00:00:00Z");
    let expired = std::time::Instant::now()
        .checked_sub(super::CACHE_TTL)
        .expect("uptime over the cache TTL");
    super::locked(super::cache()).insert(key.to_string(), (expired, Some(old.clone())));
    let (release, held) = std::sync::mpsc::channel::<()>();
    let (done, read) = std::sync::mpsc::channel();
    let new = sample_quota(0.2, "2026-01-01T00:01:00Z");
    let fetched = new.clone();
    let shown = super::shown_quota_for_key(key.to_string(), move || {
        held.recv().expect("released");
        done.send(()).expect("reported");
        Some(fetched)
    });
    assert_eq!(shown, Some(old));
    release.send(()).expect("reader waiting");
    read.recv_timeout(std::time::Duration::from_secs(5))
        .expect("read behind");
    let renewed = super::cached_quota_for_key(key, None, || panic!("already read"));
    assert_eq!(renewed, Some(new));
}
