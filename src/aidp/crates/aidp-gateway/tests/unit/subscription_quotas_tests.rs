use aidp_agents::{
    ProviderQuota, QuotaGroup, QuotaReport, QuotaSubscription, QuotaWindow, RateLimitWindow,
};

use super::{subscription_quotas, usage_level};
use aidp_api_types::UsageLevel;

fn window(name: &str, remaining_fraction: f64) -> QuotaWindow {
    QuotaWindow {
        id: name.to_string(),
        label: format!("label {name}"),
        window: name.to_string(),
        remaining_fraction,
        reset_at: Some("2026-12-02T10:00:00Z".to_string()),
    }
}

fn quota(provider: &str, runner: &str, group: &str, windows: Vec<QuotaWindow>) -> ProviderQuota {
    ProviderQuota {
        provider: provider.to_string(),
        runner: runner.to_string(),
        report: QuotaReport {
            groups: vec![QuotaGroup {
                name: group.to_string(),
                windows,
            }],
            ..QuotaReport::default()
        },
        fetched_at: String::new(),
    }
}

#[test]
fn antigravity_merges_sources_on_the_tightest_window() {
    let quotas = vec![
        quota(
            "agy",
            "antigravity",
            "Gemini Models",
            vec![window("weekly", 0.47), window("5h", 0.25)],
        ),
        quota(
            "hermes-art-agy",
            "hermes",
            "Antigravity subscription",
            vec![window("Gemini (Weekly)", 0.44), window("Gemini (5h)", 0.5)],
        ),
        quota(
            "hermes-claude",
            "hermes",
            "Claude",
            vec![window("Current week", 0.0)],
        ),
        quota("gemini", "gemini", "Gemini", vec![window("daily", 0.0)]),
    ];
    let result = subscription_quotas(&quotas);
    assert_eq!(result.len(), 1);
    let five = result[0].five_hour.as_ref().expect("five hour");
    assert_eq!((five.used_percent, five.level), (75, UsageLevel::Warn));
    assert_eq!(five.resets_at.as_deref(), Some("2026-12-02T10:00:00Z"));
    let weekly = result[0].weekly.as_ref().expect("weekly");
    assert_eq!((weekly.used_percent, weekly.level), (56, UsageLevel::Ok));
    assert_eq!(weekly.window, "Gemini (Weekly)");
}

#[test]
fn levels_follow_the_thresholds() {
    assert_eq!(usage_level(0.64), UsageLevel::Ok);
    assert_eq!(usage_level(0.65), UsageLevel::Warn);
    assert_eq!(usage_level(0.85), UsageLevel::Critical);
}

#[test]
fn claude_comes_from_the_subscription_snapshot() {
    let mut source = quota("claude", "claude", "", vec![]);
    source.report.subscription = Some(QuotaSubscription {
        five_hour: Some(RateLimitWindow {
            utilization: 0.9,
            resets_at: 1_700_000_000,
        }),
        seven_day: None,
    });
    let result = subscription_quotas(&[source]);
    assert_eq!(result.len(), 1);
    assert_eq!(result[0].subscription, "claude");
    let five = result[0].five_hour.as_ref().expect("five hour");
    assert_eq!((five.used_percent, five.level), (90, UsageLevel::Critical));
    assert_eq!(five.resets_at.as_deref(), Some("2023-11-14T22:13:20Z"));
    assert!(result[0].weekly.is_none());
}

#[test]
fn no_subscription_source_gives_nothing() {
    assert!(subscription_quotas(&[]).is_empty());
}

#[test]
fn antigravity_without_windows_keeps_the_error() {
    let mut source = quota("agy", "antigravity", "", vec![]);
    source.report.error = Some("no login".to_string());
    let result = subscription_quotas(&[source]);
    assert_eq!(result[0].error.as_deref(), Some("no login"));
    assert!(result[0].five_hour.is_none());
}

#[test]
fn antigravity_with_windows_and_error_keeps_the_windows() {
    let mut source = quota(
        "agy",
        "antigravity",
        "Gemini Models",
        vec![window("5h", 0.25)],
    );
    source.report.error = Some("timeout".to_string());
    let result = subscription_quotas(&[source]);
    assert_eq!(result.len(), 1);
    let five = result[0].five_hour.as_ref().expect("five hour");
    assert_eq!((five.used_percent, five.level), (75, UsageLevel::Warn));
    assert_eq!(result[0].error, None);
}
