use std::collections::BTreeMap;

use aidp_agents::{
    models::rate_limit_window::RateLimitWindow, ProviderEntry, ProviderQuota, ProviderRunner,
    ProvidersConfig, QuotaGroup, QuotaReport, QuotaSubscription, QuotaUsage, QuotaWindow,
};
use aidp_api_types::UsageLevel;

use super::evaluate_provider_quotas;
use crate::models::constants::quota_eval::WINDOW_MONTHLY;
use aidp_tickets::budget::WindowKind;
use aidp_util::time::MILLIS_PER_SECOND;

const NOW_MS: i64 = 1_798_190_000_000;
const RESET_5H_RFC3339: &str = "2026-12-25T14:03:25+00:00";
const RESET_7D_RFC3339: &str = "2026-12-26T22:22:55+00:00";
const RESET_MONTH_RFC3339: &str = "2027-01-01T00:00:00Z";

fn quota_window(label: &str, remaining: f64, reset_at: Option<&str>) -> QuotaWindow {
    QuotaWindow {
        id: label.to_string(),
        label: label.to_string(),
        window: label.to_string(),
        remaining_fraction: remaining,
        level: UsageLevel::of_used(1.0 - remaining),
        reset_at: reset_at.map(str::to_string),
    }
}

fn antigravity_config() -> ProvidersConfig {
    ProvidersConfig {
        default: Some("hermes-claude".to_string()),
        entries: BTreeMap::from([
            (
                "hermes-agy".to_string(),
                ProviderEntry {
                    runner: Some(ProviderRunner::Hermes),
                    args: vec!["--provider".to_string(), "antigravity".to_string()],
                    models: BTreeMap::from([
                        ("medium".to_string(), "gemini-helium-medium".to_string()),
                        ("high".to_string(), "gemini-4-neon-high".to_string()),
                    ]),
                    ..ProviderEntry::default()
                },
            ),
            (
                "hermes-art-agy".to_string(),
                ProviderEntry {
                    runner: Some(ProviderRunner::Hermes),
                    args: vec!["--provider=antigravity".to_string()],
                    models: BTreeMap::from([(
                        "high".to_string(),
                        "gemini-4-neon-high".to_string(),
                    )]),
                    ..ProviderEntry::default()
                },
            ),
        ]),
        ..ProvidersConfig::default()
    }
}

#[test]
fn antigravity_windows_filter_by_configured_model_family_and_fan_out_to_shared_profiles() {
    let config = antigravity_config();
    let quota = ProviderQuota {
        provider: "hermes-agy".to_string(),
        runner: ProviderRunner::Hermes,
        report: QuotaReport {
            groups: vec![QuotaGroup {
                name: "Antigravity subscription".to_string(),
                windows: vec![
                    quota_window("Gemini (5h)", 0.20, Some(RESET_5H_RFC3339)),
                    quota_window("Gemini (Weekly)", 0.70, Some(RESET_7D_RFC3339)),
                    quota_window("Claude/GPT (5h)", 0.01, Some(RESET_5H_RFC3339)),
                    quota_window("Claude/GPT (Weekly)", 0.02, Some(RESET_7D_RFC3339)),
                ],
            }],
            ..QuotaReport::default()
        },
        fetched_at: String::new(),
    };

    let evaluated = evaluate_provider_quotas(&config, &[quota], NOW_MS);
    assert_eq!(evaluated.len(), 2);
    for entry in evaluated {
        assert!(!entry.shared_subscription);
        let info = entry.rate_limit.expect("antigravity rate limit");
        let five_hour = info.five_hour.expect("5h");
        let seven_day = info.seven_day.expect("7d");
        assert!((five_hour.utilization - 0.80).abs() < 1e-6);
        assert!((seven_day.utilization - 0.30).abs() < 1e-6);
    }
}

#[test]
fn windows_without_reset_timestamp_receive_nominal_future_resets() {
    let config = antigravity_config();
    let quota = ProviderQuota {
        provider: "hermes-agy".to_string(),
        runner: ProviderRunner::Hermes,
        report: QuotaReport {
            groups: vec![QuotaGroup {
                name: "Antigravity subscription".to_string(),
                windows: vec![
                    quota_window("Gemini (5h)", 1.0, None),
                    quota_window("Gemini (Weekly)", 1.0, None),
                ],
            }],
            ..QuotaReport::default()
        },
        fetched_at: String::new(),
    };

    let evaluated = evaluate_provider_quotas(&config, &[quota], NOW_MS);
    let info = evaluated[0].rate_limit.as_ref().expect("rate limit");
    let now_secs = NOW_MS / MILLIS_PER_SECOND;
    assert_eq!(info.five_hour.as_ref().unwrap().utilization, 0.0);
    assert_eq!(
        info.five_hour.as_ref().unwrap().resets_at,
        now_secs + WindowKind::FiveHour.seconds()
    );
    assert_eq!(
        info.seven_day.as_ref().unwrap().resets_at,
        now_secs + WindowKind::SevenDay.seconds()
    );
}

#[test]
fn subscription_reports_preserve_exact_windows_and_mark_shared() {
    let window = RateLimitWindow {
        utilization: 0.96,
        resets_at: 1_798_192_800,
    };
    let quota = ProviderQuota {
        provider: "hermes-claude".to_string(),
        runner: ProviderRunner::Hermes,
        report: QuotaReport {
            subscription: Some(QuotaSubscription {
                five_hour: Some(window.clone()),
                seven_day: None,
            }),
            ..QuotaReport::default()
        },
        fetched_at: String::new(),
    };

    let evaluated = evaluate_provider_quotas(&ProvidersConfig::default(), &[quota], NOW_MS);
    assert_eq!(evaluated.len(), 1);
    assert!(evaluated[0].shared_subscription);
    assert_eq!(
        evaluated[0].rate_limit.as_ref().unwrap().five_hour,
        Some(window)
    );
}

#[test]
fn monthly_caps_use_worst_ratio_and_ignore_unlimited_usage() {
    let capped = ProviderQuota {
        provider: "free".to_string(),
        runner: ProviderRunner::Claude,
        report: QuotaReport {
            usage: Some(QuotaUsage {
                period: "2026-12".to_string(),
                requests: 96,
                tokens: 1_000,
                reset_at: Some(RESET_MONTH_RFC3339.to_string()),
                request_cap: Some(100),
                token_cap: Some(10_000),
            }),
            ..QuotaReport::default()
        },
        fetched_at: String::new(),
    };
    let unlimited = ProviderQuota {
        provider: "free-unlimited".to_string(),
        runner: ProviderRunner::Claude,
        report: QuotaReport {
            usage: Some(QuotaUsage {
                period: "2026-12".to_string(),
                requests: 500,
                tokens: 100_000,
                reset_at: Some(RESET_MONTH_RFC3339.to_string()),
                request_cap: None,
                token_cap: None,
            }),
            ..QuotaReport::default()
        },
        fetched_at: String::new(),
    };

    let evaluated =
        evaluate_provider_quotas(&ProvidersConfig::default(), &[capped, unlimited], NOW_MS);
    let cap = evaluated[0].monthly_cap.as_ref().expect("cap");
    assert_eq!(cap.name, WINDOW_MONTHLY);
    assert!((cap.utilization - 0.96).abs() < 1e-6);
    assert!(evaluated[1].monthly_cap.is_none());
}

#[test]
fn errored_reports_are_ignored() {
    let failed = ProviderQuota {
        provider: "hermes-agy".to_string(),
        runner: ProviderRunner::Hermes,
        report: QuotaReport::failed("timeout"),
        fetched_at: String::new(),
    };
    assert!(evaluate_provider_quotas(&antigravity_config(), &[failed], NOW_MS).is_empty());
}
