//! `/api/settings/providers`: the providers and the routing matrix of `~/.aidp/config.json`, read
//! and replaced as one document. A write reloads the running daemon, so no restart is needed.

use aidp_gateway_base::models::constants::http_status::STATUS_OK;
use aidp_gateway_base::path_segments::api_segments;
use std::net::IpAddr;

use aidp_agents::config::{CLAUDE_PROVIDER, FAKE_PROVIDER};
use aidp_agents::models::constants::routing::AUTO_PROVIDER;
use aidp_agents::{ProviderEntry, ProviderRunner, ProvidersConfig, RouteRequest};
use serde_json::Value;
use tiny_http::Method;

use crate::app_state::{shutdown_peer_allowed, App};
use crate::health::{cached_provider_health, invalidate_provider_probe};
use crate::models::provider_env_from_view::ProviderEnvFromView;
use crate::models::provider_env_view::ProviderEnvView;
use crate::models::provider_health::ProviderHealth;
use crate::models::provider_settings_request::ProviderSettingsRequest;
use crate::models::provider_settings_view::ProviderSettingsView;
use crate::models::provider_view::ProviderView;
use crate::models::route_preview_request::RoutePreviewRequest;
use crate::models::routing_view::RoutingView;
use crate::models::settings_changed_event::SettingsChangedEvent;
use crate::provider_settings_input::{
    prepare, redact_quoted, refuse_remote_execution, refuse_remote_secrets,
};
use aidp_gateway_base::bus::Bus;
use aidp_gateway_base::models::api_error::ApiError;
use aidp_gateway_base::models::constants::settings::{EVENT_SETTINGS_CHANGED, SETTINGS_SEGMENT};
use aidp_gateway_base::models::constants::{
    http_api::PROVIDERS_SEGMENT as SEGMENT_PROVIDERS,
    provider_settings::{
        DEFAULT_PREVIEW_ROLE, MASK, SECTION_PROVIDERS, SEGMENT_ROUTE_PREVIEW, SEGMENT_VOICE_SETUP,
        SESSION_PICKABLE, TIERS,
    },
};
use aidp_gateway_base::models::enums::{
    api_status::ApiStatus, provider_settings_failure::ProviderSettingsFailure,
};
use aidp_gateway_base::models::routing_status::RoutingStatus;
use aidp_gateway_base::models::setting_issue::SettingIssue;
use aidp_gateway_sessions::provider_config_file::{
    config_file, load_document, lock_updates, require_config_file, write_document,
};
use aidp_gateway_sessions::sessions::SessionManager;
use aidp_util::redaction::is_secret_name;

const UNKNOWN_PROVIDER: &str = "unknown provider";

type Failure = ProviderSettingsFailure;

/// Answers `/api/settings/providers[...]`; `None` for any other route.
pub fn handle(
    app: &App,
    method: &Method,
    path: &str,
    body: &Value,
    peer: Option<IpAddr>,
) -> Option<(u16, Value)> {
    let segments = api_segments(path);
    let segments: Vec<&str> = segments.iter().map(String::as_str).collect();
    let [SETTINGS_SEGMENT, SEGMENT_PROVIDERS, rest @ ..] = segments.as_slice() else {
        return None;
    };
    let secrets_writable = shutdown_peer_allowed(peer);
    let outcome = match (method, rest) {
        (Method::Get, []) => read(app, secrets_writable),
        (Method::Put, []) => replace(&app.sessions, &app.bus, body, secrets_writable)
            .and_then(|config| render(app, &config, secrets_writable)),
        (Method::Post, [SEGMENT_ROUTE_PREVIEW]) => preview(app, body),
        (Method::Delete, [id, "cooldown"]) => clear_cooldown(app, id, secrets_writable),
        (Method::Post, [id, SEGMENT_VOICE_SETUP]) => voice_setup(id, secrets_writable),
        _ => return None,
    };
    Some(match outcome {
        Ok(value) => (STATUS_OK, value),
        Err(failure) => failure.into_reply(),
    })
}

fn to_value(value: &impl serde::Serialize) -> Result<Value, Failure> {
    serde_json::to_value(value)
        .map_err(|error| Failure::Api(ApiStatus::Internal, error.to_string()))
}

fn stored_config() -> Result<ProvidersConfig, Failure> {
    let Some(file) = config_file() else {
        return Ok(ProvidersConfig::default());
    };
    stored_providers(&load_document(&file)?)
}

fn stored_providers(document: &Value) -> Result<ProvidersConfig, Failure> {
    ProvidersConfig::from_config_json(document).map_err(|error| {
        Failure::Api(
            ApiStatus::Conflict,
            format!(
                "config.json holds providers or routing the daemon refuses: {}",
                redact_quoted(&error.to_string())
            ),
        )
    })
}

fn read(app: &App, secrets_writable: bool) -> Result<Value, Failure> {
    render(app, &stored_config()?, secrets_writable)
}

/// The settings view of the stored config, as served to this machine; `None` when the config is invalid.
pub fn current_view(app: &App) -> Option<ProviderSettingsView> {
    Some(build_view(
        &stored_config().ok()?,
        &app.sessions.routing_status(),
        &cached_provider_health(&app.sessions),
        true,
        &|_| false,
    ))
}

fn render(app: &App, config: &ProvidersConfig, secrets_writable: bool) -> Result<Value, Failure> {
    to_value(&build_view(
        config,
        &app.sessions.routing_status(),
        &cached_provider_health(&app.sessions),
        secrets_writable,
        &|name| std::env::var_os(name).is_some_and(|value| !value.is_empty()),
    ))
}

/// The settings page of `config`: its providers with their probe and availability, its matrix.
/// `defined` tells whether the daemon's environment holds a variable.
pub fn build_view(
    config: &ProvidersConfig,
    status: &[RoutingStatus],
    health: &[ProviderHealth],
    secrets_writable: bool,
    defined: &dyn Fn(&str) -> bool,
) -> ProviderSettingsView {
    let configured = config
        .entries
        .keys()
        .map(String::as_str)
        .filter(|id| *id != CLAUDE_PROVIDER && *id != FAKE_PROVIDER);
    let providers = std::iter::once(CLAUDE_PROVIDER)
        .chain(configured)
        .map(|id| provider_view(config, status, health, id, defined, secrets_writable))
        .collect();
    ProviderSettingsView {
        default: config.default.clone(),
        tiers: TIERS.iter().map(|tier| tier.to_string()).collect(),
        runners: ProviderRunner::ALL
            .iter()
            .map(|runner| runner.as_str().to_string())
            .collect(),
        providers,
        routing: RoutingView {
            default: config.routing.default.clone(),
            rules: config.routing.rules.clone(),
            max_utilization: config.routing.max_utilization,
            cooldown_minutes: config.routing.cooldown_minutes,
        },
        secrets_writable,
    }
}

fn provider_view(
    config: &ProvidersConfig,
    status: &[RoutingStatus],
    health: &[ProviderHealth],
    id: &str,
    defined: &dyn Fn(&str) -> bool,
    local: bool,
) -> ProviderView {
    let entry = config.entries.get(id).cloned().unwrap_or_default();
    let ProviderEntry {
        program,
        args,
        models,
        runner,
        env,
        env_from,
        unenforced_rules,
        prices: _,
        catalog: _,
    } = entry;
    let probe = health.iter().find(|row| row.id == id);
    let routing = status.iter().find(|row| row.provider == id);
    let found = probe.is_some_and(|row| row.found);
    let cooldown_until = routing
        .and_then(|row| row.cooldown_until_ms)
        .and_then(chrono::DateTime::from_timestamp_millis)
        .map(aidp_util::time::iso_millis);
    ProviderView {
        id: id.to_string(),
        builtin: id == CLAUDE_PROVIDER,
        runner: config.runner_of(id).or(runner),
        program,
        args: if local {
            args
        } else {
            args.iter().map(|_| MASK.to_string()).collect()
        },
        models: aidp_agents::canonical_models(&models),
        env: env
            .into_iter()
            .map(|(name, value)| env_view(name, value, local))
            .collect(),
        env_from: env_from
            .into_iter()
            .map(|(name, source)| ProviderEnvFromView {
                defined: local.then(|| defined(&source)),
                name,
                source,
            })
            .collect(),
        unenforced_rules,
        on_subscription: routing.is_some_and(|row| row.on_subscription),
        found,
        session_pickable: found && SESSION_PICKABLE.contains(&id),
        version: probe.filter(|_| local).and_then(|row| row.version.clone()),
        cooldown_until,
        unavailable_reason: routing.and_then(|row| row.unavailable.clone()),
        voice: aidp_gateway_sessions::builtin_providers::provider_for(config, id)
            .and_then(|provider| provider.voice()),
    }
}

fn mask_userinfo(value: &str) -> String {
    let Some((scheme, rest)) = value.split_once("://") else {
        return value.to_string();
    };
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    match rest[..end].rfind('@') {
        Some(at) => format!("{scheme}://{MASK}{}", &rest[at..]),
        None => value.to_string(),
    }
}

fn env_view(name: String, value: String, local: bool) -> ProviderEnvView {
    let secret = is_secret_name(&name);
    let value = if local { value } else { mask_userinfo(&value) };
    ProviderEnvView {
        name,
        secret,
        set: true,
        value: (!secret).then_some(value),
    }
}

/// Replaces the `providers` and `routing` keys of the config file with the body, then hands the
/// new config to `sessions`; the `settings.changed` event goes out when the file changed.
pub fn replace(
    sessions: &SessionManager,
    bus: &Bus,
    body: &Value,
    secrets_writable: bool,
) -> Result<ProvidersConfig, Failure> {
    let request: ProviderSettingsRequest = serde_json::from_value(body.clone()).map_err(|_| {
        Failure::Invalid(vec![SettingIssue::new(
            "",
            "the body is not a provider settings document",
        )])
    })?;
    refuse_remote_secrets(&request, secrets_writable)?;
    let file = require_config_file()?;
    let config = {
        let _guard = lock_updates();
        let current = load_document(&file)?;
        let prepared = prepare(&request, &current)?;
        if !secrets_writable {
            refuse_remote_execution(&stored_providers(&current)?, &prepared.config)?;
        }
        if prepared.document != current {
            write_document(&file, &prepared.document)?;
            bus.emit(
                EVENT_SETTINGS_CHANGED,
                to_value(&SettingsChangedEvent {
                    section: SECTION_PROVIDERS,
                })?,
            );
        }
        sessions.set_providers_config(prepared.config.clone());
        prepared.config
    };
    invalidate_provider_probe();
    Ok(config)
}

fn preview(app: &App, body: &Value) -> Result<Value, Failure> {
    let request: RoutePreviewRequest = serde_json::from_value(body.clone()).map_err(|_| {
        Failure::Api(
            ApiStatus::BadRequest,
            "invalid route preview body".to_string(),
        )
    })?;
    let route = RouteRequest {
        role: request
            .role
            .filter(|role| !role.trim().is_empty())
            .unwrap_or_else(|| DEFAULT_PREVIEW_ROLE.to_string()),
        tier: request.model.filter(|model| !model.trim().is_empty()),
        kind: request.kind,
        template: request.template,
        stage: request.stage,
        prompt_chars: request.prompt.chars().count(),
        text: request.prompt,
    };
    to_value(&app.sessions.preview_route(&route))
}

fn clear_cooldown(app: &App, id: &str, secrets_writable: bool) -> Result<Value, Failure> {
    let config = stored_config()?;
    if id == FAKE_PROVIDER || !config.knows(id) || id == AUTO_PROVIDER {
        return Err(Failure::Api(
            ApiStatus::NotFound,
            format!("{UNKNOWN_PROVIDER} `{id}`"),
        ));
    }
    app.sessions.clear_cooldown(id);
    render(app, &config, secrets_writable)
}

/// Runs the voice setup of provider `id`: it writes files under the user home, so a remote peer is refused.
pub fn voice_setup(id: &str, local: bool) -> Result<Value, Failure> {
    if !local {
        return Err(Failure::ExecutionFromRemote(format!(
            "{SECTION_PROVIDERS}.{id}.{SEGMENT_VOICE_SETUP}"
        )));
    }
    let provider = aidp_gateway_sessions::builtin_providers::provider_for(&stored_config()?, id)
        .ok_or_else(|| Failure::Api(ApiStatus::NotFound, format!("{UNKNOWN_PROVIDER} `{id}`")))?;
    match provider.setup_voice() {
        Ok(report) => to_value(&report),
        Err(error) => {
            let api = ApiError::from(anyhow::Error::from(error));
            Err(Failure::Api(api.status, api.message))
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/provider_settings_tests.rs"]
mod tests;
