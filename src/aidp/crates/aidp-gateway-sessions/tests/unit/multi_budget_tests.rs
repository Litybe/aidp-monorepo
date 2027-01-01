use aidp_agents::RateWindowSignal;
use aidp_tickets::budget::{BudgetStats, Verdict, WindowKind};
use aidp_tickets::config::BudgetConfig;

use super::{budget_holds, evaluate_multi_budget, to_budget_state};
use crate::models::provider_budget_input::ProviderBudgetInput;
use aidp_agents::models::rate_limit_window::RateLimitWindow;
use aidp_gateway_base::models::rate_limit_info::RateLimitInfo;

const NOW_MS: i64 = 1_798_190_000_000;
const NOW_SECS: i64 = NOW_MS / 1000;

fn rate_info(u5: f64, reset_5h_in_secs: i64, u7: f64, reset_7d_in_secs: i64) -> RateLimitInfo {
    RateLimitInfo {
        status: "allowed".to_string(),
        is_using_overage: false,
        five_hour: Some(RateLimitWindow {
            utilization: u5,
            resets_at: NOW_SECS + reset_5h_in_secs,
        }),
        seven_day: Some(RateLimitWindow {
            utilization: u7,
            resets_at: NOW_SECS + reset_7d_in_secs,
        }),
        observed_at: NOW_MS,
    }
}

fn sub_input(provider: &str, info: Option<RateLimitInfo>) -> ProviderBudgetInput {
    ProviderBudgetInput {
        provider: provider.to_string(),
        on_subscription: true,
        rate_limit: info,
        monthly_cap: None,
        cooldown_until_ms: None,
        unreflected: 0,
    }
}

#[test]
fn allows_fallback_when_primary_is_saturated_and_secondary_has_room() {
    let inputs = [
        sub_input("hermes-claude", Some(rate_info(0.96, 3600, 0.40, 86_400))),
        sub_input("hermes-agy", Some(rate_info(0.60, 7200, 0.25, 86_400))),
    ];
    let cfg = BudgetConfig::default();
    let eval = evaluate_multi_budget(&inputs, 0, &[], &BudgetStats::default(), &cfg, NOW_MS);
    assert!(matches!(eval.verdict, Verdict::Allow { max_launches, .. } if max_launches > 0));
    assert_eq!(eval.active_provider.as_deref(), Some("hermes-agy"));
    assert_eq!(eval.fallback_from.as_deref(), Some("hermes-claude"));
    assert_eq!(eval.providers.len(), 2);
    assert!(!eval.providers[0].available);
    assert!(eval.providers[1].available);

    let state = to_budget_state(&eval, &cfg);
    assert_eq!(
        state.verdict,
        Some(aidp_tickets::models::enums::verdict_kind::VerdictKind::Allow)
    );
    assert_eq!(state.active_provider.as_deref(), Some("hermes-agy"));
    assert_eq!(state.fallback_from.as_deref(), Some("hermes-claude"));
    assert!(state.why.contains("hermes-agy"));
}

#[test]
fn waits_on_earliest_reset_when_every_provider_is_saturated() {
    let inputs = [
        sub_input("hermes-claude", Some(rate_info(0.96, 7200, 0.40, 86_400))),
        sub_input("hermes-agy", Some(rate_info(0.95, 1800, 0.30, 86_400))),
    ];
    let cfg = BudgetConfig::default();
    let eval = evaluate_multi_budget(&inputs, 0, &[], &BudgetStats::default(), &cfg, NOW_MS);
    match eval.verdict {
        Verdict::Wait {
            until_ms, window, ..
        } => {
            assert_eq!(window, WindowKind::FiveHour);
            assert_eq!(until_ms, (NOW_SECS + 1800) * 1000 + 60_000);
        }
        other => panic!("expected wait, got {other:?}"),
    }
    assert_eq!(eval.active_provider, None);
    assert_eq!(eval.fallback_from, None);
}

#[test]
fn monthly_cap_blocks_non_subscription_provider_until_reset() {
    let capped = ProviderBudgetInput {
        provider: "free".to_string(),
        on_subscription: false,
        rate_limit: None,
        monthly_cap: Some(RateWindowSignal {
            name: "monthly".to_string(),
            utilization: 0.96,
            resets_at_ms: NOW_MS + 3_600_000,
        }),
        cooldown_until_ms: None,
        unreflected: 0,
    };
    let cfg = BudgetConfig::default();
    let eval = evaluate_multi_budget(&[capped], 0, &[], &BudgetStats::default(), &cfg, NOW_MS);
    assert!(
        matches!(eval.verdict, Verdict::Wait { until_ms, .. } if until_ms == NOW_MS + 3_600_000)
    );
    assert_eq!(eval.providers[0].utilization_monthly, Some(0.96));
    assert_eq!(eval.providers[0].utilization_7d, None);
    assert_eq!(
        budget_holds(&eval),
        [("free".to_string(), NOW_MS + 3_600_000)].into()
    );
}

#[test]
fn an_unknown_provider_that_already_runs_its_one_session_is_held() {
    let inputs = [
        sub_input("hermes-claude", None),
        sub_input("hermes-agy", Some(rate_info(0.10, 3600, 0.10, 86_400))),
    ];
    let cfg = BudgetConfig::default();
    let eval = evaluate_multi_budget(&inputs, 1, &[], &BudgetStats::default(), &cfg, NOW_MS);
    assert_eq!(eval.active_provider.as_deref(), Some("hermes-agy"));
    assert_eq!(
        budget_holds(&eval),
        [("hermes-claude".to_string(), i64::MAX)].into()
    );
}

#[test]
fn cooldown_blocks_provider_and_falls_back_to_non_subscription_provider() {
    let mut primary = sub_input("hermes-claude", Some(rate_info(0.20, 3600, 0.20, 86_400)));
    primary.cooldown_until_ms = Some(NOW_MS + 1_200_000);
    let secondary = ProviderBudgetInput {
        provider: "free".to_string(),
        on_subscription: false,
        rate_limit: None,
        monthly_cap: None,
        cooldown_until_ms: None,
        unreflected: 0,
    };
    let cfg = BudgetConfig::default();
    let eval = evaluate_multi_budget(
        &[primary, secondary],
        0,
        &[],
        &BudgetStats::default(),
        &cfg,
        NOW_MS,
    );
    assert!(matches!(eval.verdict, Verdict::Allow { max_launches, .. } if max_launches > 0));
    assert_eq!(eval.active_provider.as_deref(), Some("free"));
    assert_eq!(eval.fallback_from.as_deref(), Some("hermes-claude"));
    assert!(!eval.providers[0].available);
    assert!(eval.providers[1].available);
}
