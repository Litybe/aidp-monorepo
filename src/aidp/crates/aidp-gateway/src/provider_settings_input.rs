//! A `PUT /api/settings/providers` body turned into the config document it stands for, checked
//! as a whole, every refusal named by the path of the body field at fault.

use std::collections::BTreeMap;

use aidp_agents::config::FAKE_PROVIDER;
use aidp_agents::models::constants::routing::{
    AUTO_PROVIDER, DEFAULT_CLAUDE_MAX_UTILIZATION, DEFAULT_COOLDOWN_MINUTES, ROUTING_KEY,
};
use aidp_agents::models::routing_conditions::RoutingConditions;
use aidp_agents::models::routing_rule::RoutingRule;
use aidp_agents::{
    ProviderEntry, ProviderRunner, ProvidersConfig, RoutingConfig, UnenforcedRules, PROVIDERS_KEY,
};
use serde_json::{Map, Value};

use crate::models::constants::provider_settings::{
    MESSAGE_BAD_CONDITION, MESSAGE_BAD_ENV_NAME, MESSAGE_BLANK, MESSAGE_CLAUDE_RUNNER,
    MESSAGE_COOLDOWN, MESSAGE_DUPLICATE_ENV, MESSAGE_DUPLICATE_ID, MESSAGE_EMPTY_CHAIN,
    MESSAGE_NO_STORED_SECRET, MESSAGE_NO_VALUE, MESSAGE_RESERVED_ID, MESSAGE_RUNNER_REQUIRED,
    MESSAGE_UNENFORCED_RULES, MESSAGE_UTILIZATION, MESSAGE_VALUE_AND_KEEP, SECRET_NAME_MARKERS,
};
use crate::models::enums::ProviderSettingsFailure;
use crate::models::provider_input::ProviderInput;
use crate::models::provider_settings_request::ProviderSettingsRequest;
use crate::models::routing_input::RoutingInput;
use crate::models::rule_input::RuleInput;
use crate::models::setting_issue::SettingIssue;
use crate::provider_registry::RunnerRegistry;

const DEFAULT_KEY: &str = "default";
const ENV_KEY: &str = "env";
const UNENFORCED_RULES_KEY: &str = "unenforcedRules";
const UNENFORCED_RULES_FILE_KEY: &str = "unenforced_rules";
const RESERVED_IDS: [&str; 3] = [AUTO_PROVIDER, FAKE_PROVIDER, DEFAULT_KEY];
const REDACTION: &str = "\"…\"";

/// The config document a valid request stands for, and the config it loads as.
#[derive(Debug)]
pub struct Prepared {
    pub document: Value,
    pub config: ProvidersConfig,
}

/// True when the name of an environment variable marks its value as a secret.
pub fn is_secret_name(name: &str) -> bool {
    let upper = name.to_uppercase();
    SECRET_NAME_MARKERS
        .iter()
        .any(|marker| upper.contains(marker))
}

/// `message` with every double-quoted run replaced, so an echoed value never reaches a reply.
pub fn redact_quoted(message: &str) -> String {
    message
        .split('"')
        .enumerate()
        .fold(String::new(), |mut redacted, (index, part)| {
            redacted.push_str(if index % 2 == 1 { REDACTION } else { part });
            redacted
        })
}

/// Refuses a secret value that does not come from a loopback peer; `keep` is always allowed.
pub fn refuse_remote_secrets(
    request: &ProviderSettingsRequest,
    secrets_writable: bool,
) -> Result<(), ProviderSettingsFailure> {
    let carries_secret = request
        .providers
        .iter()
        .flat_map(|provider| &provider.env)
        .any(|item| item.value.is_some() && is_secret_name(item.name.trim()));
    if carries_secret && !secrets_writable {
        return Err(ProviderSettingsFailure::SecretFromRemote);
    }
    Ok(())
}

/// The document that replaces the `providers` and `routing` keys of `current`, when valid.
pub fn prepare(
    registry: &RunnerRegistry,
    request: &ProviderSettingsRequest,
    current: &Value,
) -> Result<Prepared, ProviderSettingsFailure> {
    let mut issues = Vec::new();
    let mut providers = ProvidersConfig {
        default: request.default.clone(),
        ..ProvidersConfig::default()
    };
    for (index, input) in request.providers.iter().enumerate() {
        if let Some((id, entry)) =
            build_entry(registry, index, input, current, &providers, &mut issues)
        {
            providers.entries.insert(id, entry);
        }
    }
    drop_empty_defaults(registry, &mut providers);
    check_default(&providers, &mut issues);
    let routing = build_routing(&request.routing, &providers, &mut issues);
    if !issues.is_empty() {
        return Err(ProviderSettingsFailure::Invalid(issues));
    }
    let mut document = current.clone();
    if let Some(object) = document.as_object_mut() {
        object.insert(PROVIDERS_KEY.to_string(), to_value(&providers));
        object.insert(ROUTING_KEY.to_string(), to_value(&routing));
    }
    match ProvidersConfig::from_config_json(&document) {
        Ok(config) => Ok(Prepared { document, config }),
        Err(error) => Err(ProviderSettingsFailure::Invalid(vec![SettingIssue::new(
            "",
            redact_quoted(&error.to_string()),
        )])),
    }
}

fn to_value(value: &impl serde::Serialize) -> Value {
    serde_json::to_value(value).unwrap_or(Value::Null)
}

fn issue(path: impl Into<String>, message: impl Into<String>) -> SettingIssue {
    SettingIssue::new(path, message)
}

fn drop_empty_defaults(registry: &RunnerRegistry, providers: &mut ProvidersConfig) {
    for id in registry.default_ids() {
        if providers.entries.get(id) == Some(&ProviderEntry::default()) {
            providers.entries.remove(id);
        }
    }
}

fn check_default(providers: &ProvidersConfig, issues: &mut Vec<SettingIssue>) {
    let Some(default) = providers.default.as_deref() else {
        return;
    };
    if default == FAKE_PROVIDER || !providers.knows(default) {
        issues.push(issue(DEFAULT_KEY, format!("unknown provider `{default}`")));
    }
}

fn build_entry(
    registry: &RunnerRegistry,
    index: usize,
    input: &ProviderInput,
    current: &Value,
    built: &ProvidersConfig,
    issues: &mut Vec<SettingIssue>,
) -> Option<(String, ProviderEntry)> {
    let id = input.id.trim();
    let label = if id.is_empty() {
        index.to_string()
    } else {
        id.to_string()
    };
    let prefix = format!("{PROVIDERS_KEY}.{label}");
    let refusal = if id.is_empty() {
        Some(MESSAGE_BLANK)
    } else if RESERVED_IDS.contains(&id) {
        Some(MESSAGE_RESERVED_ID)
    } else if built.entries.contains_key(id) {
        Some(MESSAGE_DUPLICATE_ID)
    } else {
        None
    };
    if let Some(message) = refusal {
        issues.push(issue(format!("{prefix}.id"), message));
    }
    let runner = build_runner(registry, id, input.runner.as_deref(), &prefix, issues);
    let env = build_env(id, input, current, &prefix, issues);
    for (tier, model) in &input.models {
        if tier.trim().is_empty() || model.trim().is_empty() {
            issues.push(issue(format!("{prefix}.models.{tier}"), MESSAGE_BLANK));
        }
    }
    let program = input
        .program
        .as_deref()
        .map(str::trim)
        .filter(|program| !program.is_empty())
        .map(str::to_string);
    let entry = ProviderEntry {
        program,
        args: input.args.clone(),
        models: input.models.clone(),
        runner,
        env,
        unenforced_rules: build_unenforced_rules(id, input, current, &prefix, issues),
    };
    refusal.is_none().then(|| (id.to_string(), entry))
}

/// The value of the body; one left out keeps the stored value, so a page that does not know the key keeps it.
fn build_unenforced_rules(
    id: &str,
    input: &ProviderInput,
    current: &Value,
    prefix: &str,
    issues: &mut Vec<SettingIssue>,
) -> UnenforcedRules {
    let Some(named) = input.unenforced_rules.as_deref() else {
        return current
            .get(PROVIDERS_KEY)
            .and_then(|providers| providers.get(id))
            .and_then(|entry| entry.get(UNENFORCED_RULES_FILE_KEY))
            .and_then(|stored| serde_json::from_value(stored.clone()).ok())
            .unwrap_or_default();
    };
    UnenforcedRules::ALL
        .into_iter()
        .find(|candidate| candidate.as_str() == named)
        .unwrap_or_else(|| {
            issues.push(issue(
                format!("{prefix}.{UNENFORCED_RULES_KEY}"),
                MESSAGE_UNENFORCED_RULES,
            ));
            UnenforcedRules::default()
        })
}

fn build_runner(
    registry: &RunnerRegistry,
    id: &str,
    runner: Option<&str>,
    prefix: &str,
    issues: &mut Vec<SettingIssue>,
) -> Option<ProviderRunner> {
    let named = runner.map(str::trim).filter(|name| !name.is_empty());
    let path = format!("{prefix}.runner");
    if let Some(fixed) = registry.fixed_runner(id) {
        if named.is_some_and(|name| name != fixed.as_str()) {
            issues.push(issue(path, MESSAGE_CLAUDE_RUNNER));
        }
        return None;
    }
    let Some(name) = named else {
        issues.push(issue(path, MESSAGE_RUNNER_REQUIRED));
        return None;
    };
    let runners = registry.runners();
    let found = runners
        .iter()
        .copied()
        .find(|candidate| candidate.as_str() == name);
    if found.is_none() {
        let known: Vec<&str> = runners.iter().map(|r| r.as_str()).collect();
        issues.push(issue(
            path,
            format!("unknown runner `{name}`, use {}", known.join(" or ")),
        ));
    }
    found
}

fn stored_value<'a>(current: &'a Value, id: &str, name: &str) -> Option<&'a str> {
    current
        .get(PROVIDERS_KEY)?
        .get(id)?
        .get(ENV_KEY)?
        .get(name)?
        .as_str()
}

fn valid_env_name(name: &str) -> bool {
    !name.is_empty()
        && !name
            .chars()
            .any(|character| character == '=' || character == '\0' || character.is_whitespace())
}

fn build_env(
    id: &str,
    input: &ProviderInput,
    current: &Value,
    prefix: &str,
    issues: &mut Vec<SettingIssue>,
) -> BTreeMap<String, String> {
    let mut env = BTreeMap::new();
    for item in &input.env {
        let name = item.name.trim();
        let path = format!("{prefix}.{ENV_KEY}.{name}");
        if !valid_env_name(name) {
            issues.push(issue(path, MESSAGE_BAD_ENV_NAME));
        } else if env.contains_key(name) {
            issues.push(issue(path, MESSAGE_DUPLICATE_ENV));
        } else {
            match (&item.value, item.keep) {
                (Some(_), true) => issues.push(issue(path, MESSAGE_VALUE_AND_KEEP)),
                (Some(value), false) => {
                    env.insert(name.to_string(), value.clone());
                }
                (None, true) => match stored_value(current, id, name) {
                    Some(value) => {
                        env.insert(name.to_string(), value.to_string());
                    }
                    None => issues.push(issue(path, MESSAGE_NO_STORED_SECRET)),
                },
                (None, false) => issues.push(issue(path, MESSAGE_NO_VALUE)),
            }
        }
    }
    env
}

fn check_chain(
    path: &str,
    chain: &[String],
    providers: &ProvidersConfig,
    issues: &mut Vec<SettingIssue>,
) {
    let refused: Vec<&str> = chain
        .iter()
        .map(String::as_str)
        .filter(|id| *id == AUTO_PROVIDER || *id == FAKE_PROVIDER || !providers.knows(id))
        .collect();
    if !refused.is_empty() {
        issues.push(issue(
            path,
            format!("unknown provider(s): {}", refused.join(", ")),
        ));
    }
}

fn build_routing(
    input: &RoutingInput,
    providers: &ProvidersConfig,
    issues: &mut Vec<SettingIssue>,
) -> RoutingConfig {
    let prefix = ROUTING_KEY;
    check_chain(
        &format!("{prefix}.default"),
        &input.default,
        providers,
        issues,
    );
    let utilization = input
        .claude_max_utilization
        .unwrap_or(DEFAULT_CLAUDE_MAX_UTILIZATION);
    if !(utilization > 0.0 && utilization <= 1.0) {
        issues.push(issue(
            format!("{prefix}.claudeMaxUtilization"),
            MESSAGE_UTILIZATION,
        ));
    }
    let cooldown = match input.cooldown_minutes {
        Some(minutes) if minutes < 0 => {
            issues.push(issue(format!("{prefix}.cooldownMinutes"), MESSAGE_COOLDOWN));
            DEFAULT_COOLDOWN_MINUTES
        }
        Some(minutes) => minutes as u64,
        None => DEFAULT_COOLDOWN_MINUTES,
    };
    let rules = input
        .rules
        .iter()
        .enumerate()
        .map(|(index, rule)| build_rule(index, rule, providers, issues))
        .collect();
    RoutingConfig {
        default: input.default.clone(),
        rules,
        claude_max_utilization: utilization,
        cooldown_minutes: cooldown,
    }
}

fn build_rule(
    index: usize,
    input: &RuleInput,
    providers: &ProvidersConfig,
    issues: &mut Vec<SettingIssue>,
) -> RoutingRule {
    let prefix = format!("{ROUTING_KEY}.rules.{index}");
    if input.name.trim().is_empty() {
        issues.push(issue(format!("{prefix}.name"), MESSAGE_BLANK));
    }
    if input.use_chain.is_empty() {
        issues.push(issue(format!("{prefix}.use"), MESSAGE_EMPTY_CHAIN));
    }
    check_chain(
        &format!("{prefix}.use"),
        &input.use_chain,
        providers,
        issues,
    );
    RoutingRule {
        name: input.name.clone(),
        when: build_conditions(&prefix, &input.when, issues),
        use_chain: input.use_chain.clone(),
    }
}

fn build_conditions(
    prefix: &str,
    when: &Map<String, Value>,
    issues: &mut Vec<SettingIssue>,
) -> RoutingConditions {
    let mut accepted = Map::new();
    for (key, value) in when.iter().filter(|(_, value)| !value.is_null()) {
        let single = Value::Object(Map::from_iter([(key.clone(), value.clone())]));
        match serde_json::from_value::<RoutingConditions>(single) {
            Ok(_) => {
                accepted.insert(key.clone(), value.clone());
            }
            Err(error) => issues.push(issue(
                format!("{prefix}.when.{key}"),
                format!(
                    "{MESSAGE_BAD_CONDITION}: {}",
                    redact_quoted(&error.to_string())
                ),
            )),
        }
    }
    serde_json::from_value(Value::Object(accepted)).unwrap_or_default()
}

#[cfg(test)]
#[path = "../tests/unit/provider_settings_input_tests.rs"]
mod tests;
