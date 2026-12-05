//! A `PUT /api/settings/providers` body turned into the config document it stands for, checked
//! as a whole, every refusal named by the path of the body field at fault.

use std::collections::{BTreeMap, BTreeSet};

use aidp_agents::config::{CLAUDE_PROVIDER, FAKE_PROVIDER};
use aidp_agents::models::constants::routing::{
    DEFAULT_COOLDOWN_MINUTES, DEFAULT_MAX_UTILIZATION, ROUTING_KEY,
};
use aidp_agents::models::routing_conditions::RoutingConditions;
use aidp_agents::models::routing_rule::RoutingRule;
use aidp_agents::AgentError;
use aidp_agents::{
    ProviderEntry, ProviderRunner, ProvidersConfig, RoutingConfig, UnenforcedRules, PROVIDERS_KEY,
};
use serde_json::{Map, Value};

use crate::models::constants::provider_settings::{
    MESSAGE_BAD_CONDITION, MESSAGE_BAD_ENV_NAME, MESSAGE_BLANK, MESSAGE_CLAUDE_RUNNER,
    MESSAGE_COOLDOWN, MESSAGE_DUPLICATE_ENV, MESSAGE_DUPLICATE_ID, MESSAGE_NO_STORED_SECRET,
    MESSAGE_NO_VALUE, MESSAGE_RESERVED_ID, MESSAGE_RUNNER_REQUIRED, MESSAGE_UNENFORCED_RULES,
    MESSAGE_VALUE_AND_KEEP, SECRET_NAME_MARKERS, SECRET_NAME_WORDS,
};
use crate::models::enums::ProviderSettingsFailure;
use crate::models::provider_env_from_input::ProviderEnvFromInput;
use crate::models::provider_input::ProviderInput;
use crate::models::provider_settings_request::ProviderSettingsRequest;
use crate::models::routing_input::RoutingInput;
use crate::models::rule_input::RuleInput;
use crate::models::setting_issue::SettingIssue;

const DEFAULT_KEY: &str = "default";
const ENV_KEY: &str = "env";
const ARGS_KEY: &str = "args";
const ENV_FROM_KEY: &str = "envFrom";
const ENV_FROM_FILE_KEY: &str = "env_from";
const UNENFORCED_RULES_KEY: &str = "unenforcedRules";
const UNENFORCED_RULES_FILE_KEY: &str = "unenforced_rules";
const RESERVED_IDS: [&str; 2] = [FAKE_PROVIDER, DEFAULT_KEY];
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
        || upper
            .split('_')
            .any(|word| SECRET_NAME_WORDS.contains(&word))
}

fn first_map_difference(
    stored: &BTreeMap<String, String>,
    next: &BTreeMap<String, String>,
) -> Option<String> {
    stored
        .keys()
        .chain(next.keys())
        .find(|name| stored.get(*name) != next.get(*name))
        .cloned()
}

/// Refuses a `next` config that differs from `stored` in what a provider runs or with which
/// environment, per provider; the failure names the first path at fault. Models and routing are free.
pub fn refuse_remote_execution(
    stored: &ProvidersConfig,
    next: &ProvidersConfig,
) -> Result<(), ProviderSettingsFailure> {
    let ids: BTreeSet<&String> = stored.entries.keys().chain(next.entries.keys()).collect();
    for id in ids {
        let prefix = format!("{PROVIDERS_KEY}.{id}");
        let (before, after) = (stored.entries.get(id), next.entries.get(id));
        if id.as_str() != CLAUDE_PROVIDER && before.is_some() != after.is_some() {
            return Err(refused(prefix));
        }
        let (before, after) = (
            before.cloned().unwrap_or_default(),
            after.cloned().unwrap_or_default(),
        );
        if before.runner != after.runner {
            return Err(refused(format!("{prefix}.runner")));
        }
        if before.program != after.program {
            return Err(refused(format!("{prefix}.program")));
        }
        if before.args != after.args {
            return Err(refused(format!("{prefix}.args")));
        }
        if let Some(name) = first_map_difference(&before.env, &after.env) {
            return Err(refused(format!("{prefix}.{ENV_KEY}.{name}")));
        }
        if let Some(name) = first_map_difference(&before.env_from, &after.env_from) {
            return Err(refused(format!("{prefix}.{ENV_FROM_KEY}.{name}")));
        }
        if before.unenforced_rules != after.unenforced_rules {
            return Err(refused(format!("{prefix}.{UNENFORCED_RULES_KEY}")));
        }
    }
    Ok(())
}

fn refused(path: String) -> ProviderSettingsFailure {
    ProviderSettingsFailure::ExecutionFromRemote(path)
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
    request: &ProviderSettingsRequest,
    current: &Value,
) -> Result<Prepared, ProviderSettingsFailure> {
    let mut issues = Vec::new();
    let mut providers = ProvidersConfig {
        default: request.default.clone(),
        ..ProvidersConfig::default()
    };
    for (index, input) in request.providers.iter().enumerate() {
        if let Some((id, entry)) = build_entry(index, input, current, &providers, &mut issues) {
            providers.entries.insert(id, entry);
        }
    }
    drop_empty_claude(&mut providers);
    let routing = build_routing(&request.routing, &mut issues);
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
            api_path_of(&error),
            redact_quoted(&error.to_string()),
        )])),
    }
}

/// The body path of a loader refusal that names a field of the file; `""` for a whole-body one.
fn api_path_of(error: &AgentError) -> String {
    match error {
        AgentError::ConfigField { path, .. } => path.replace("max_utilization", "maxUtilization"),
        _ => String::new(),
    }
}

fn to_value(value: &impl serde::Serialize) -> Value {
    serde_json::to_value(value).unwrap_or(Value::Null)
}

fn issue(path: impl Into<String>, message: impl Into<String>) -> SettingIssue {
    SettingIssue::new(path, message)
}

fn drop_empty_claude(providers: &mut ProvidersConfig) {
    if providers.entries.get(CLAUDE_PROVIDER) == Some(&ProviderEntry::default()) {
        providers.entries.remove(CLAUDE_PROVIDER);
    }
}

fn build_entry(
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
    let runner = build_runner(id, input.runner.as_deref(), &prefix, issues);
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
        args: input
            .args
            .clone()
            .unwrap_or_else(|| stored_field(current, id, ARGS_KEY)),
        models: aidp_agents::canonical_models(&input.models),
        runner,
        env,
        env_from: build_env_from(id, input, current, &prefix, issues),
        unenforced_rules: build_unenforced_rules(id, input, current, &prefix, issues),
        prices: stored_field(current, id, "prices"),
        catalog: stored_field(current, id, "catalog"),
    };
    refusal.is_none().then(|| (id.to_string(), entry))
}

fn stored_field<T: serde::de::DeserializeOwned + Default>(
    current: &Value,
    id: &str,
    key: &str,
) -> T {
    current
        .get(PROVIDERS_KEY)
        .and_then(|providers| providers.get(id))
        .and_then(|entry| entry.get(key))
        .and_then(|stored| serde_json::from_value(stored.clone()).ok())
        .unwrap_or_default()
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
    id: &str,
    runner: Option<&str>,
    prefix: &str,
    issues: &mut Vec<SettingIssue>,
) -> Option<ProviderRunner> {
    let named = runner.map(str::trim).filter(|name| !name.is_empty());
    let path = format!("{prefix}.runner");
    if id == CLAUDE_PROVIDER {
        if named.is_some_and(|name| name != ProviderRunner::Claude.as_str()) {
            issues.push(issue(path, MESSAGE_CLAUDE_RUNNER));
        }
        return None;
    }
    let Some(name) = named else {
        issues.push(issue(path, MESSAGE_RUNNER_REQUIRED));
        return None;
    };
    let found = ProviderRunner::ALL
        .into_iter()
        .find(|candidate| candidate.as_str() == name);
    if found.is_none() {
        let known: Vec<&str> = ProviderRunner::ALL.iter().map(|r| r.as_str()).collect();
        issues.push(issue(
            path,
            format!("unknown runner, use {}", known.join(" or ")),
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

/// The links of the body; one left out keeps the stored links, so a page that does not know the key keeps them.
fn build_env_from(
    id: &str,
    input: &ProviderInput,
    current: &Value,
    prefix: &str,
    issues: &mut Vec<SettingIssue>,
) -> BTreeMap<String, String> {
    let Some(links) = input.env_from.as_deref() else {
        return current
            .get(PROVIDERS_KEY)
            .and_then(|providers| providers.get(id))
            .and_then(|entry| entry.get(ENV_FROM_FILE_KEY))
            .and_then(|stored| serde_json::from_value(stored.clone()).ok())
            .unwrap_or_default();
    };
    let mut env_from = BTreeMap::new();
    for ProviderEnvFromInput { name, source } in links {
        let (name, source) = (name.trim(), source.trim());
        let path = format!("{prefix}.{ENV_FROM_KEY}.{name}");
        if !valid_env_name(name) || !valid_env_name(source) {
            issues.push(issue(path, MESSAGE_BAD_ENV_NAME));
        } else if env_from
            .insert(name.to_string(), source.to_string())
            .is_some()
        {
            issues.push(issue(path, MESSAGE_DUPLICATE_ENV));
        }
    }
    env_from
}

fn build_routing(input: &RoutingInput, issues: &mut Vec<SettingIssue>) -> RoutingConfig {
    let cooldown = match input.cooldown_minutes {
        Some(minutes) if minutes < 0 => {
            issues.push(issue(
                format!("{ROUTING_KEY}.cooldownMinutes"),
                MESSAGE_COOLDOWN,
            ));
            DEFAULT_COOLDOWN_MINUTES
        }
        Some(minutes) => minutes as u64,
        None => DEFAULT_COOLDOWN_MINUTES,
    };
    RoutingConfig {
        default: input.default.clone(),
        rules: input
            .rules
            .iter()
            .enumerate()
            .map(|(index, rule)| build_rule(index, rule, issues))
            .collect(),
        max_utilization: input.max_utilization.unwrap_or(DEFAULT_MAX_UTILIZATION),
        cooldown_minutes: cooldown,
    }
}

fn build_rule(index: usize, input: &RuleInput, issues: &mut Vec<SettingIssue>) -> RoutingRule {
    let prefix = format!("{ROUTING_KEY}.rules.{index}");
    if input.name.trim().is_empty() {
        issues.push(issue(format!("{prefix}.name"), MESSAGE_BLANK));
    }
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
