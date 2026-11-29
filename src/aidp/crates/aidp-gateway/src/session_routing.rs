//! The routing side of the session manager: signals, decisions, cooldowns and the quota outcome of a session.

use super::*;
use crate::models::routing_status::RoutingStatus;
use aidp_agents::routing::unavailable_reason;
use aidp_agents::{ProviderSignals, RouteRequest, RoutingDecision};

impl SessionManager {
    /// The ids of the registered providers that draw on a subscription.
    fn subscription_providers(&self) -> Vec<String> {
        lock(&self.providers)
            .iter()
            .filter(|(_, provider)| provider.on_subscription())
            .map(|(id, _)| id.clone())
            .collect()
    }

    /// The ids of the registered providers that draw on a subscription of their own.
    fn isolated_providers(&self) -> Vec<String> {
        lock(&self.providers)
            .iter()
            .filter(|(_, provider)| provider.on_subscription() && provider.own_subscription())
            .map(|(id, _)| id.clone())
            .collect()
    }

    /// The quota signals now: the windows each subscription provider reported and the running cooldowns.
    pub(super) fn routing_signals(&self) -> ProviderSignals {
        let subscription = self.subscription_providers();
        let routing = lock(&self.routing);
        crate::routing::signals(
            &subscription,
            &self.isolated_providers(),
            &routing.rate_limits,
            &routing.cooldowns,
            now_ms(),
        )
    }

    /// The decision the matrix would take for `request` now; nothing is logged or remembered.
    pub fn preview_route(&self, request: &RouteRequest) -> RoutingDecision {
        aidp_agents::route(
            request,
            &lock(&self.providers_config),
            &self.routing_signals(),
        )
    }

    /// Routes `request` now and logs the decision; for a caller that launches the agent itself.
    pub fn route(&self, request: &RouteRequest, run_id: Option<&str>) -> RoutingDecision {
        let decision = self.preview_route(request);
        self.record_decision(&new_id(), request, &decision, None, run_id);
        decision
    }

    /// Appends the decision line of `decision_id` and publishes it.
    pub(super) fn record_decision(
        &self,
        decision_id: &str,
        request: &RouteRequest,
        decision: &RoutingDecision,
        session_id: Option<&str>,
        run_id: Option<&str>,
    ) {
        let record =
            crate::routing::decision_record(decision_id, request, decision, session_id, run_id);
        crate::routing::append_record(&self.state_dir, &record);
        self.bus.emit(
            crate::models::constants::routing::EVENT_ROUTING_DECIDED,
            serde_json::to_value(&record).unwrap_or(Value::Null),
        );
    }

    /// Drops the cooldown and the rate-limit snapshot of every provider in `removed`.
    pub(super) fn forget_routing_of(&self, removed: &[String]) {
        let mut routing = lock(&self.routing);
        let before = routing.cooldowns.len();
        routing.cooldowns.retain(|id, _| !removed.contains(id));
        routing.rate_limits.retain(|id, _| !removed.contains(id));
        if routing.cooldowns.len() != before {
            crate::routing::save_cooldowns(&self.state_dir, &routing.cooldowns);
        }
    }

    /// Keeps the last rate-limit snapshot `provider` reported.
    pub(super) fn note_provider_rate_limit(&self, provider: &str, info: &RateLimitInfo) {
        lock(&self.routing)
            .rate_limits
            .insert(provider.to_string(), info.clone());
    }

    /// Puts `provider` out of the auto-routing chains for the configured cooldown. A provider
    /// already cooling down keeps its end and nothing is written.
    pub(super) fn start_cooldown(&self, provider: &str) {
        let minutes = lock(&self.providers_config).routing.cooldown_minutes;
        let now = now_ms();
        let mut routing = lock(&self.routing);
        if routing
            .cooldowns
            .get(provider)
            .is_some_and(|until| *until > now)
        {
            return;
        }
        routing.cooldowns.insert(
            provider.to_string(),
            crate::routing::cooldown_end(now, minutes),
        );
        routing.cooldowns.retain(|_, until| *until > now);
        crate::routing::save_cooldowns(&self.state_dir, &routing.cooldowns);
    }

    /// Ends the cooldown of `provider`; true when it was cooling down. The file is written only then.
    pub fn clear_cooldown(&self, provider: &str) -> bool {
        let mut routing = lock(&self.routing);
        let removed = routing.cooldowns.remove(provider).is_some();
        if removed {
            routing.cooldowns.retain(|_, until| *until > now_ms());
            crate::routing::save_cooldowns(&self.state_dir, &routing.cooldowns);
        }
        removed
    }

    /// Each registered provider with what keeps it out of a chain now, for the settings view.
    pub fn routing_status(&self) -> Vec<RoutingStatus> {
        let signals = self.routing_signals();
        let config = lock(&self.providers_config);
        lock(&self.providers)
            .iter()
            .map(|(id, provider)| RoutingStatus {
                provider: id.clone(),
                on_subscription: provider.on_subscription(),
                cooldown_until_ms: signals
                    .cooldowns
                    .get(id)
                    .copied()
                    .filter(|until| *until > signals.now_ms),
                unavailable: unavailable_reason(&config, &signals, id),
            })
            .collect()
    }

    /// True once when the auto-routed session `id` ended on a quota error; its provider is cooling down.
    pub fn take_quota_failure(&self, id: &str) -> bool {
        lock(&self.routing).quota_failed.remove(id)
    }

    /// Notes how session `id` ended: a failed turn whose error text (`provider_error`, never assistant
    /// text) names a quota starts its provider's cooldown. Runs before the status turns final.
    pub(super) fn note_session_end(&self, id: &str, provider_error: Option<&str>) -> bool {
        let Some(record) = self.snapshot(id) else {
            return false;
        };
        let Some(provider) = record.provider.as_deref() else {
            return false;
        };
        let quota_error = provider_error.is_some_and(|text| {
            lock(&self.providers)
                .get(provider)
                .is_some_and(|registered| registered.is_quota_failure(text))
        });
        if quota_error {
            self.start_cooldown(provider);
            let mut routing = lock(&self.routing);
            if routing.routed.contains(id) && record.origin.is(OriginKind::Run) {
                routing.quota_failed.insert(id.to_string());
            }
        }
        quota_error
    }

    /// Appends the outcome line of an auto-routed session that ended.
    pub(super) fn record_outcome(&self, record: &SessionRecord, quota_error: bool) {
        if !lock(&self.routing).routed.remove(&record.id) {
            return;
        }
        let line = crate::routing::outcome_record(
            &record.id,
            record.provider.as_deref().unwrap_or_default(),
            record.status,
            quota_error,
            record.exit_code,
        );
        crate::routing::append_record(&self.state_dir, &line);
    }
}
