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
