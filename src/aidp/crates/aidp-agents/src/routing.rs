use aidp_util::time::MILLIS_PER_SECOND;
use std::cell::OnceCell;

use crate::models::constants::routing::{
    AUTO_PROVIDER, DEFAULT_RULE_NAME, REASON_BUDGET, REASON_COOLDOWN, REASON_WINDOW,
};
use crate::models::enums::agent_error::AgentError;
use crate::models::provider_availability::ProviderAvailability;
use crate::models::provider_signals::ProviderSignals;
use crate::models::resolve_request::ResolveRequest;
use crate::models::resolved::Resolved;
use crate::models::route_request::RouteRequest;
use crate::models::routing_conditions::RoutingConditions;
use crate::models::routing_decision::RoutingDecision;
use crate::resolve::resolve_provider;
use crate::tier::canonical_tier;
use crate::{config::CLAUDE_PROVIDER, ProvidersConfig};

fn any_equal(wanted: &[String], actual: &str) -> bool {
    wanted.iter().any(|item| item.eq_ignore_ascii_case(actual))
}

fn optional_equal(wanted: &[String], actual: Option<&str>) -> bool {
    wanted.is_empty() || actual.is_some_and(|value| any_equal(wanted, value))
}

/// `lowered` holds the lowercase prompt, computed on the first rule that has keywords.
fn conditions_match(
    conditions: &RoutingConditions,
    request: &RouteRequest,
    lowered: &OnceCell<String>,
) -> bool {
    (conditions.roles.is_empty() || any_equal(&conditions.roles, &request.role))
        && (conditions.tiers.is_empty()
            || request.tier.as_deref().is_some_and(|tier| {
                let tier = canonical_tier(tier);
                conditions
                    .tiers
                    .iter()
                    .any(|wanted| canonical_tier(wanted) == tier)
            }))
        && (conditions.kinds.is_empty() || conditions.kinds.contains(&request.kind))
        && optional_equal(&conditions.templates, request.template.as_deref())
        && optional_equal(&conditions.stages, request.stage.as_deref())
        && conditions
            .min_prompt_chars
            .is_none_or(|minimum| request.prompt_chars >= minimum)
        && conditions
            .max_prompt_chars
            .is_none_or(|maximum| request.prompt_chars <= maximum)
        && (conditions.keywords.is_empty()
            || conditions.keywords.iter().any(|keyword| {
                lowered
                    .get_or_init(|| request.text.to_lowercase())
                    .contains(&keyword.to_lowercase())
            }))
}

/// The single provider `auto` stands for when the matrix has no chain: the config default, else `claude`.
fn fallback_chain(config: &ProvidersConfig) -> Vec<String> {
    let default = config.default_id();
    let id = if default == AUTO_PROVIDER {
        CLAUDE_PROVIDER
    } else {
        default
    };
    vec![id.to_string()]
}

/// The first rule whose every condition holds, else `default`; with the chain it selects.
pub fn select_chain(request: &RouteRequest, config: &ProvidersConfig) -> (String, Vec<String>) {
    let routing = &config.routing;
    let lowered = OnceCell::new();
    let matched = routing
        .rules
        .iter()
        .find(|rule| conditions_match(&rule.when, request, &lowered))
        .map(|rule| (rule.name.clone(), rule.use_chain.clone()))
        .unwrap_or_else(|| (DEFAULT_RULE_NAME.to_string(), routing.default.clone()));
    if matched.1.is_empty() {
        return (matched.0, fallback_chain(config));
    }
    matched
}

/// Why `provider` cannot take a launch now, `None` when it can: under a cooldown, held by the
/// budget, or a tracked window it reported is at the threshold and has not reset.
pub fn unavailable_reason(
    config: &ProvidersConfig,
    signals: &ProviderSignals,
    provider: &str,
) -> Option<String> {
    if let Some(until) = signals
        .cooldowns
        .get(provider)
        .filter(|until| **until > signals.now_ms)
    {
        return Some(format!("{REASON_COOLDOWN} {until}"));
    }
    if signals
        .budget_holds
        .get(provider)
        .is_some_and(|until| *until > signals.now_ms)
    {
        return Some(REASON_BUDGET.to_string());
    }
    let maximum = config.routing.max_utilization;
    signals
        .windows
        .get(provider)?
        .iter()
        .find(|window| window.utilization >= maximum && window.resets_at_ms > signals.now_ms)
        .map(|window| {
            format!(
                "{REASON_WINDOW} {} at {:.0}%",
                window.name,
                window.utilization * 100.0
            )
        })
}

/// The matrix applied to one launch: the matched rule, the availability of its chain and the pick.
pub fn route(
    request: &RouteRequest,
    config: &ProvidersConfig,
    signals: &ProviderSignals,
) -> RoutingDecision {
    route_screened(request, config, signals, &|_| None)
}

fn evaluate_chain(
    rule: String,
    chain: Vec<String>,
    config: &ProvidersConfig,
    signals: &ProviderSignals,
    refuses: &dyn Fn(&str) -> Option<String>,
) -> RoutingDecision {
    let availability: Vec<ProviderAvailability> = chain
        .iter()
        .map(|provider| {
            let reason =
                unavailable_reason(config, signals, provider).or_else(|| refuses(provider));
            ProviderAvailability {
                provider: provider.clone(),
                available: reason.is_none(),
                reason,
            }
        })
        .collect();
    let first_available = availability
        .iter()
        .find(|entry| entry.available)
        .map(|entry| entry.provider.clone());
    let none_available = first_available.is_none();
    let chosen = first_available.unwrap_or_else(|| chain[0].clone());
    RoutingDecision {
        rule,
        chain,
        availability,
        chosen,
        none_available,
    }
}

/// [`route`] where `refuses` gives the reason a provider cannot run this launch: it is skipped like an unavailable one.
pub fn route_screened(
    request: &RouteRequest,
    config: &ProvidersConfig,
    signals: &ProviderSignals,
    refuses: &dyn Fn(&str) -> Option<String>,
) -> RoutingDecision {
    let (rule, chain) = select_chain(request, config);
    evaluate_chain(rule, chain, config, signals, refuses)
}

/// [`route_screened`] with `pinned` ahead of the chain: it is kept when no provider is available.
pub fn route_pinned(
    pinned: &str,
    request: &RouteRequest,
    config: &ProvidersConfig,
    signals: &ProviderSignals,
    refuses: &dyn Fn(&str) -> Option<String>,
) -> RoutingDecision {
    let (rule, selected) = select_chain(request, config);
    let mut chain = vec![pinned.to_string()];
    for provider in selected {
        if !chain.iter().any(|existing| existing == &provider) {
            chain.push(provider);
        }
    }
    evaluate_chain(rule, chain, config, signals, refuses)
}

/// `resolve_provider`, then the matrix when the provider it names is `auto`; the chosen provider
/// is resolved like an explicit launch override.
pub fn resolve_routed(
    request: &ResolveRequest,
    route_request: &RouteRequest,
    config: &ProvidersConfig,
    signals: &ProviderSignals,
) -> Result<(Resolved, Option<RoutingDecision>), AgentError> {
    resolve_screened(request, route_request, config, signals, &|_| None)
}

/// [`resolve_routed`] where `refuses` gives the reason a provider cannot run the launch: the matrix
/// skips it like an unavailable one. A pinned provider that refuses is kept, so the launch says why.
pub fn resolve_screened(
    request: &ResolveRequest,
    route_request: &RouteRequest,
    config: &ProvidersConfig,
    signals: &ProviderSignals,
    refuses: &dyn Fn(&str) -> Option<String>,
) -> Result<(Resolved, Option<RoutingDecision>), AgentError> {
    let resolved = resolve_provider(request, config)?;
    if resolved.provider == AUTO_PROVIDER {
        let decision = route_screened(route_request, config, signals, refuses);
        let chosen = ResolveRequest {
            launch_override: Some(decision.chosen.clone()),
            tier: request.tier.clone(),
            ..ResolveRequest::default()
        };
        return Ok((resolve_provider(&chosen, config)?, Some(decision)));
    }
    if !request.fallback_on_unavailable {
        return Ok((resolved, None));
    }
    if unavailable_reason(config, signals, &resolved.provider).is_none() {
        return Ok((resolved, None));
    }
    let decision = route_pinned(&resolved.provider, route_request, config, signals, refuses);
    if decision.none_available || decision.chosen == resolved.provider {
        return Ok((resolved, Some(decision)));
    }
    let chosen = ResolveRequest {
        launch_override: Some(decision.chosen.clone()),
        tier: request.tier.clone(),
        ..ResolveRequest::default()
    };
    Ok((resolve_provider(&chosen, config)?, Some(decision)))
}

/// True when `text` contains one of the lowercase `markers`, compared ignoring case.
pub fn has_quota_marker(text: &str, markers: &[&str]) -> bool {
    let lower = text.to_lowercase();
    markers.iter().any(|marker| lower.contains(marker))
}

/// Converts the seconds a rate-limit window resets at into the milliseconds the signals use.
pub fn seconds_to_millis(seconds: i64) -> i64 {
    seconds.saturating_mul(MILLIS_PER_SECOND)
}

#[cfg(test)]
#[path = "../tests/unit/routing_tests.rs"]
mod routing_tests;
