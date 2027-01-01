//! Token usage, quotas and costs.

use super::*;

const DEFAULT_RATE_HISTORY_LIMIT: usize = 200;

pub(super) const QUERY_FROM: &str = "from";
pub(super) const QUERY_TO: &str = "to";

fn load_providers_config() -> Result<aidp_agents::ProvidersConfig, String> {
    match aidp_util::paths::home_dir() {
        Some(home) => aidp_agents::ProvidersConfig::load(&home).map_err(|error| error.to_string()),
        None => Ok(aidp_agents::ProvidersConfig::default()),
    }
}

pub(super) fn route(request: ApiRequest<'_>) -> anyhow::Result<Reply> {
    let ApiRequest {
        app,
        method,
        segs,
        q,
        ..
    } = request;
    let qs = |key: &str| text_param(q, key);
    let qn = |key: &str, default: usize| number_param(q, key, default);
    Ok(match (method.clone(), segs) {
        (Method::Get, ["usage"]) => {
            let from = qs(QUERY_FROM).map(|v| aidp_gateway_sessions::usage::normalize_bound(&v));
            let to = qs(QUERY_TO).map(|v| aidp_gateway_sessions::usage::normalize_bound(&v));
            let group_by = qs("groupBy").unwrap_or_else(|| "day".to_string());
            let all = app
                .sessions
                .stream(aidp_gateway_base::models::session_query::SessionQuery {
                    from: from.clone(),
                    to: to.clone(),
                    ..Default::default()
                });
            if aidp_gateway_sessions::ticket_cost::is_contextual_group(&group_by) {
                let report = aidp_gateway_sessions::cost_routes::usage_report(
                    &all,
                    from.as_deref(),
                    to.as_deref(),
                    &group_by,
                    app.vault_root.as_deref(),
                );
                return Ok(Reply::Json(STATUS_OK, json!(report)));
            }
            match aidp_gateway_sessions::usage::aggregate(
                &all,
                from.as_deref(),
                to.as_deref(),
                &group_by,
            ) {
                Ok(r) => Reply::Json(STATUS_OK, json!(r)),
                Err(e) => api_err(e),
            }
        }
        (Method::Get, ["pixellab", "balance"]) => {
            let reply = aidp_gateway_sessions::run_costs::balance_report(app.vault_root.as_deref());
            Reply::Json(STATUS_OK, reply)
        }
        (Method::Get, ["cost", "anomalies"]) => {
            let from = qs(QUERY_FROM).map(|v| aidp_gateway_sessions::usage::normalize_bound(&v));
            let to = qs(QUERY_TO).map(|v| aidp_gateway_sessions::usage::normalize_bound(&v));
            let all = app
                .sessions
                .stream(aidp_gateway_base::models::session_query::SessionQuery {
                    from: from.clone(),
                    to: to.clone(),
                    ..Default::default()
                });
            let report = aidp_gateway_sessions::cost_routes::anomaly_report(
                &all,
                from.as_deref(),
                to.as_deref(),
            );
            Reply::Json(STATUS_OK, json!(report))
        }
        (Method::Get, ["usage", "provider-quotas"]) => {
            let config = match load_providers_config() {
                Ok(config) => config,
                Err(error) => return Ok(err(STATUS_INTERNAL, error)),
            };
            let providers = crate::provider_quotas::shown_provider_quotas(
                &config,
                app.sessions.known_subscription().as_ref(),
            );
            let subscriptions = crate::subscription_quotas::subscription_quotas(&providers);
            Reply::Json(
                STATUS_OK,
                json!({ "providers": providers, "subscriptions": subscriptions }),
            )
        }
        (Method::Post, ["usage", "provider-quotas", "refresh"]) => {
            let config = match load_providers_config() {
                Ok(config) => config,
                Err(error) => return Ok(err(STATUS_INTERNAL, error)),
            };
            let providers = crate::provider_quotas::refresh_provider_quotas(
                &config,
                app.sessions.known_subscription().as_ref(),
            );
            app.dispatcher
                .apply_provider_quotas(&config, &providers, true);
            let subscriptions = crate::subscription_quotas::subscription_quotas(&providers);
            Reply::Json(
                STATUS_OK,
                json!({ "providers": providers, "subscriptions": subscriptions }),
            )
        }
        (Method::Get, ["usage", "rate-limit"]) => Reply::Json(
            STATUS_OK,
            json!(app
                .sessions
                .rate_limit_history(qn(QUERY_LIMIT, DEFAULT_RATE_HISTORY_LIMIT))),
        ),

        _ => err(STATUS_NOT_FOUND, ROUTE_NOT_FOUND),
    })
}
