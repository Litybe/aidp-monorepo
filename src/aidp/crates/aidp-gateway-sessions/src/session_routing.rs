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

    /// The quota signals now: the windows each subscription provider reported, monthly caps and cooldowns.
    pub fn routing_signals(&self) -> ProviderSignals {
        let subscription = self.subscription_providers();
        let isolated = self.isolated_providers();
        let shared_fallback = self.rate_limit();
        let routing = lock(&self.routing);
        let mut rate_limits = routing.rate_limits.clone();
        if let Some(fallback) = shared_fallback {
            let shared_ids: Vec<&String> = subscription
                .iter()
                .filter(|id| !isolated.contains(id))
                .collect();
            let fresher_present = shared_ids
                .iter()
                .filter_map(|id| rate_limits.get(*id))
                .any(|info| info.observed_at >= fallback.observed_at);
            if !fresher_present {
                if let Some(first_shared) = shared_ids.first() {
                    rate_limits.insert((*first_shared).clone(), fallback);
                }
            }
        }
        let mut signals = crate::routing::signals(
            &subscription,
            &isolated,
            &rate_limits,
            &routing.cooldowns,
            now_ms(),
        );
        for (provider, cap) in &routing.monthly_caps {
            signals
                .windows
                .entry(provider.clone())
                .or_default()
                .push(cap.clone());
        }
        signals
    }

    /// The signals a launch is routed on: an `autonomous` one also leaves the providers the last
    /// budget evaluation holds, so that it starts where the dispatcher saw room.
    pub fn launch_signals(&self, autonomous: bool) -> ProviderSignals {
        let mut signals = self.routing_signals();
        if autonomous {
            signals.budget_holds = lock(&self.routing).budget_holds.clone();
        }
        signals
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
    /// An `autonomous` launch also skips the providers the budget holds; a `pinned` one comes first.
    pub fn route(
        &self,
        request: &RouteRequest,
        run_id: Option<&str>,
        autonomous: bool,
        pinned: Option<&str>,
    ) -> RoutingDecision {
        let config = self.providers_config();
        let signals = self.launch_signals(autonomous);
        let decision = match pinned {
            Some(provider) => {
                aidp_agents::route_pinned(provider, request, &config, &signals, &|_| None)
            }
            None => aidp_agents::route(request, &config, &signals),
        };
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

    /// Drops the cooldown, rate-limit snapshot and monthly cap of every provider in `removed`.
    pub(super) fn forget_routing_of(&self, removed: &[String]) {
        let mut routing = lock(&self.routing);
        let before = routing.cooldowns.len();
        routing.cooldowns.retain(|id, _| !removed.contains(id));
        routing.rate_limits.retain(|id, _| !removed.contains(id));
        routing.monthly_caps.retain(|id, _| !removed.contains(id));
        if routing.cooldowns.len() != before {
            crate::routing::save_cooldowns(&self.state_dir, &routing.cooldowns);
        }
    }

    /// Keeps the last rate-limit snapshot `provider` reported.
    pub fn note_provider_rate_limit(&self, provider: &str, info: &RateLimitInfo) {
        lock(&self.routing)
            .rate_limits
            .insert(provider.to_string(), info.clone());
    }

    /// Keeps or clears the monthly cap window observed for `provider`.
    pub fn note_provider_monthly_cap(
        &self,
        provider: &str,
        cap: Option<aidp_agents::RateWindowSignal>,
    ) {
        let mut routing = lock(&self.routing);
        match cap {
            Some(signal) => {
                routing.monthly_caps.insert(provider.to_string(), signal);
            }
            None => {
                routing.monthly_caps.remove(provider);
            }
        }
    }

    /// Whether `provider` is registered and backed by a rate-limited subscription.
    pub fn provider_on_subscription(&self, provider: &str) -> bool {
        lock(&self.providers)
            .get(provider)
            .is_some_and(|registered| registered.on_subscription())
    }

    /// Whether `provider` owns an isolated subscription separate from the shared host plan.
    pub fn provider_is_isolated_subscription(&self, provider: &str) -> bool {
        lock(&self.providers)
            .get(provider)
            .is_some_and(|registered| registered.on_subscription() && registered.own_subscription())
    }

    /// Live rate-limit snapshot applicable to `provider`, respecting shared vs isolated accounts.
    pub fn provider_rate_limit(&self, provider: &str) -> Option<RateLimitInfo> {
        let (on_sub, own_sub, shared_ids) = {
            let providers = lock(&self.providers);
            let registered = providers.get(provider)?;
            let on_sub = registered.on_subscription();
            let own_sub = registered.own_subscription();
            let shared_ids: Vec<String> = if on_sub && !own_sub {
                providers
                    .iter()
                    .filter(|(_, item)| item.on_subscription() && !item.own_subscription())
                    .map(|(id, _)| id.clone())
                    .collect()
            } else {
                Vec::new()
            };
            (on_sub, own_sub, shared_ids)
        };
        if !on_sub {
            return None;
        }
        if own_sub {
            return lock(&self.routing).rate_limits.get(provider).cloned();
        }
        let fallback = self.rate_limit();
        let routing = lock(&self.routing);
        shared_ids
            .iter()
            .filter_map(|id| routing.rate_limits.get(id))
            .chain(fallback.as_ref())
            .max_by_key(|info| info.observed_at)
            .cloned()
    }

    /// Monthly cap signal observed for `provider`, if any.
    pub fn provider_monthly_cap(&self, provider: &str) -> Option<aidp_agents::RateWindowSignal> {
        lock(&self.routing).monthly_caps.get(provider).cloned()
    }

    /// Active cooldown end timestamp (ms) of `provider` at `now_ms`, if any.
    pub fn provider_cooldown_until(&self, provider: &str, now_ms: i64) -> Option<i64> {
        lock(&self.routing)
            .cooldowns
            .get(provider)
            .copied()
            .filter(|until| *until > now_ms)
    }

    /// Feeds every normalized provider quota report into routing signals and shared subscription history.
    /// Returns `true` when at least one provider snapshot or monthly cap changed.
    pub fn apply_provider_quotas(
        &self,
        config: &ProvidersConfig,
        quotas: &[aidp_agents::ProviderQuota],
        observed_at_ms: i64,
    ) -> bool {
        let evaluated =
            crate::provider_quota_eval::evaluate_provider_quotas(config, quotas, observed_at_ms);
        let mut changed = false;
        let mut shared_info = None;
        for entry in evaluated {
            if let Some(info) = entry.rate_limit {
                let prev = lock(&self.routing)
                    .rate_limits
                    .get(&entry.provider)
                    .cloned();
                if prev.as_ref().map(|item| (&item.five_hour, &item.seven_day))
                    != Some((&info.five_hour, &info.seven_day))
                {
                    changed = true;
                }
                self.note_provider_rate_limit(&entry.provider, &info);
                if entry.shared_subscription && shared_info.is_none() {
                    shared_info = Some(info);
                }
            }
            let prev_cap = lock(&self.routing)
                .monthly_caps
                .get(&entry.provider)
                .cloned();
            if prev_cap != entry.monthly_cap {
                changed = true;
            }
            self.note_provider_monthly_cap(&entry.provider, entry.monthly_cap);
        }
        if let Some(info) = shared_info {
            self.on_rate_limit(info);
        }
        changed
    }

    /// Evaluates the multi-provider budget verdict across the configured default routing chain, and
    /// keeps the providers it holds so that the launches it allows start on one of the others.
    pub fn evaluate_budget(
        &self,
        running_records: &[SessionRecord],
        mix: &[String],
        stats: &aidp_tickets::budget::BudgetStats,
        cfg: &aidp_tickets::config::BudgetConfig,
        now_ms: i64,
    ) -> crate::models::multi_budget_evaluation::MultiBudgetEvaluation {
        let config = self.providers_config();
        let chain = crate::multi_budget::routing_chain(&config);
        let running_dispatcher = running_records
            .iter()
            .filter(|rec| {
                rec.origin.kind == crate::models::constants::multi_budget::DISPATCHER_ORIGIN_KIND
            })
            .count();
        let inputs: Vec<crate::models::provider_budget_input::ProviderBudgetInput> = chain
            .into_iter()
            .map(|provider| {
                let on_subscription = self.provider_on_subscription(&provider);
                let isolated = self.provider_is_isolated_subscription(&provider);
                let rate_limit = self.provider_rate_limit(&provider);
                let unreflected = match rate_limit.as_ref() {
                    Some(info) => running_records
                        .iter()
                        .filter(|rec| {
                            rec.origin.kind
                                == crate::models::constants::multi_budget::DISPATCHER_ORIGIN_KIND
                                && chrono::DateTime::parse_from_rfc3339(&rec.started_at)
                                    .map(|dt| dt.timestamp_millis() > info.observed_at)
                                    .unwrap_or(false)
                                && if isolated {
                                    rec.provider.as_deref() == Some(provider.as_str())
                                } else {
                                    rec.provider.as_deref().is_none_or(|name| {
                                        !self.provider_is_isolated_subscription(name)
                                    })
                                }
                        })
                        .count(),
                    None => 0,
                };
                crate::models::provider_budget_input::ProviderBudgetInput {
                    on_subscription,
                    rate_limit,
                    monthly_cap: self.provider_monthly_cap(&provider),
                    cooldown_until_ms: self.provider_cooldown_until(&provider, now_ms),
                    unreflected,
                    provider,
                }
            })
            .collect();
        let evaluation = crate::multi_budget::evaluate_multi_budget(
            &inputs,
            running_dispatcher,
            mix,
            stats,
            cfg,
            now_ms,
        );
        lock(&self.routing).budget_holds = crate::multi_budget::budget_holds(&evaluation);
        evaluation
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
            routing.budget_holds.remove(provider);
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
