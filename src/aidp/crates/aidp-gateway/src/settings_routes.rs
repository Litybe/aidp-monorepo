//! `GET` and `PUT` of `/api/settings/routing|budget|models`: `routing.yaml` and
//! `config.yaml` (in the state directory) as JSON. A `PUT` is checked against the daemon's own types before the file
//! is written (temporary file, then rename); the dispatcher rereads both files on every tick, so
//! no restart is ever needed.

use crate::app_state::App;
use crate::models::budget_settings::BudgetSettings;
use crate::models::enums::SettingsSection;
use crate::models::models_settings::ModelsSettings;
use crate::settings_yaml::{apply_to_value, patch_leaves, replace_section, LeafEdit};
use aidp_core::model_policy::{load_policy, ModelPolicy};
use aidp_core::models::agents_settings::{is_folder_name, is_model_name};
use aidp_core::models::enums::ModelTier;
use aidp_core::models::system_settings::SystemSettings;
use aidp_core::settings::{Limit, LIMITS};
use aidp_gateway_base::models::constants::http_api::NO_VAULT_MESSAGE;
use aidp_gateway_base::models::constants::http_status::STATUS_OK;
use aidp_gateway_base::models::constants::settings::{
    AGENT_EMBEDDING_FIELD, AGENT_MODEL_FIELDS, BUDGET_FIELDS, CRITERIA_LIST_KEYS,
    CRITERIA_TEXT_KEYS, DEFAULTS_KEYS, EVENT_SETTINGS_CHANGED, KEY_DEFAULTS, KEY_MATCH, KEY_MAX,
    KEY_MIN, KEY_MODELS, KEY_RELOAD_REQUIRED, KEY_REPOS, KEY_ROUTE, KEY_RULES, KEY_SERVICE,
    KEY_SYSTEM, KEY_TRACK, MAX_PERCENT, MEMORY_OVERLAP_FIELD, MESSAGE_FOLDER_NAME,
    MESSAGE_MODEL_NAME, MESSAGE_NEGATIVE, MESSAGE_RATIO, REPO_KEYS, ROUTING_SECTIONS,
    SECTION_AGENTS, SECTION_MEMORY, SETTINGS_SEGMENT, SYSTEM_RATIO_PATHS, SYSTEM_READ_ONLY_SECTION,
    SYSTEM_RESTART_SECTION, SYSTEM_SECTIONS, TRACK_NAMES,
};
use aidp_gateway_base::models::enums::{
    api_status::ApiStatus, field_kind::FieldKind, settings_failure::SettingsFailure,
};
use aidp_gateway_base::models::setting_issue::SettingIssue;
use aidp_gateway_base::path_segments::api_segments;
use aidp_gateway_sessions::provider_config_file::read_text;
use aidp_tickets::config::{self, Config, RepoRoute, Routing};
use aidp_tickets::models::enums::budget_route::BudgetRoute;
use aidp_tickets::models::rule::Rule;
use aidp_tickets::models::token_amount::TokenAmount;
use aidp_tickets::models::track::Track;
use aidp_tickets::night_mode::parse_hhmm;
use aidp_tickets::routing::summary_regex_error;
use aidp_util::json_merge::merge_json;
use aidp_util::names::{CONFIG_YAML_FILE as CONFIG_FILE, ROUTING_FILE};
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};
use tiny_http::Method;

type Outcome = Result<(Value, bool), SettingsFailure>;

fn failure(status: ApiStatus, message: impl ToString) -> SettingsFailure {
    SettingsFailure::Api(status, message.to_string())
}

/// The route names as a sentence lists them: "code, art, ... or audio".
fn route_names() -> String {
    let [first @ .., last] = BudgetRoute::ALL.map(BudgetRoute::as_str);
    format!("{} or {last}", first.join(", "))
}

/// Answers `/api/settings/<section>`; `None` for any other route.
pub fn handle(app: &App, method: &Method, path: &str, body: &Value) -> Option<(u16, Value)> {
    let segments = api_segments(path);
    let segments: Vec<&str> = segments.iter().map(String::as_str).collect();
    let [SETTINGS_SEGMENT, name] = segments.as_slice() else {
        return None;
    };
    let section = SettingsSection::parse(name)?;
    let vault = app.vault_root.as_deref();
    let outcome = match method {
        Method::Get => read(vault, section).map(|value| (value, false)),
        Method::Put => write(vault, section, body),
        _ => return None,
    };
    Some(match outcome {
        Ok((value, changed)) => {
            if changed {
                app.bus.emit(
                    EVENT_SETTINGS_CHANGED,
                    json!({ "section": section.as_str() }),
                );
                if section == SettingsSection::System {
                    // A raised session ceiling starts the launches it now admits.
                    app.sessions.drain_queue();
                }
            }
            (STATUS_OK, value)
        }
        Err(failure) => failure.into_reply(),
    })
}

fn read(vault: Option<&Path>, section: SettingsSection) -> Result<Value, SettingsFailure> {
    let vault = ensure_vault(vault)?;
    match section {
        SettingsSection::Routing => {
            ensure_routing_readable(&todo_file(vault, ROUTING_FILE)?)?;
            Ok(routing_value(&config::load_routing(vault)))
        }
        SettingsSection::Budget => {
            ensure_config_readable(&todo_file(vault, CONFIG_FILE)?)?;
            to_json(&BudgetSettings::from(&config::load(vault)))
        }
        SettingsSection::System => {
            ensure_config_readable(&todo_file(vault, CONFIG_FILE)?)?;
            system_reply(vault)
        }
        SettingsSection::Models => {
            ensure_config_readable(&todo_file(vault, CONFIG_FILE)?)?;
            to_json(&ModelsSettings::new(load_policy(&todo_file(
                vault,
                CONFIG_FILE,
            )?)))
        }
    }
}

/// The whole file must load as a [`Routing`]: the tolerant loader drops what it cannot read,
/// so a later write would erase it.
fn ensure_routing_readable(file: &Path) -> Result<(), SettingsFailure> {
    let text = read_text(file, "")?;
    let mut document = parse_document(file, &text)?;
    if let Some(mapping) = document.as_mapping_mut() {
        mapping.retain(|_, value| !value.is_null());
    }
    let refused = |detail: String| {
        failure(
            ApiStatus::Conflict,
            format!("{ROUTING_FILE} cannot be edited: {detail}"),
        )
    };
    let routing: Routing =
        serde_yaml::from_value(document).map_err(|error| refused(error.to_string()))?;
    let bad_regex = routing
        .rules
        .iter()
        .filter_map(|rule| rule.r#match.summary_regex.as_deref())
        .find_map(summary_regex_error);
    match bad_regex {
        Some(detail) => Err(refused(detail)),
        None => Ok(()),
    }
}

/// The document must deserialize into a [`Config`].
fn ensure_config_readable(file: &Path) -> Result<(), SettingsFailure> {
    let text = read_text(file, config::default_yaml())?;
    let document = parse_document(file, &text)?;
    serde_yaml::from_value::<Config>(document)
        .map(|_| ())
        .map_err(|error| {
            failure(
                ApiStatus::Conflict,
                format!("{CONFIG_FILE} cannot be edited: {error}"),
            )
        })
}

fn write(vault: Option<&Path>, section: SettingsSection, body: &Value) -> Outcome {
    let vault = ensure_vault(vault)?;
    let (mut reply, changed) = match section {
        SettingsSection::Routing => write_routing(vault, body)?,
        SettingsSection::Budget => write_budget(vault, body)?,
        SettingsSection::Models => write_models(vault, body)?,
        SettingsSection::System => write_system(vault, body)?,
    };
    if let Some(object) = reply.as_object_mut() {
        object
            .entry(KEY_RELOAD_REQUIRED.to_string())
            .or_insert(Value::Bool(false));
        object.insert("changed".to_string(), Value::Bool(changed));
    }
    Ok((reply, changed))
}

fn ensure_vault(vault: Option<&Path>) -> Result<&Path, SettingsFailure> {
    vault.ok_or_else(|| failure(ApiStatus::Config, NO_VAULT_MESSAGE))
}

fn to_json(value: &impl serde::Serialize) -> Result<Value, SettingsFailure> {
    serde_json::to_value(value).map_err(|error| failure(ApiStatus::Internal, error))
}

fn strip_nulls(value: Value) -> Value {
    match value {
        Value::Object(object) => Value::Object(
            object
                .into_iter()
                .filter(|(_, child)| !child.is_null())
                .map(|(key, child)| (key, strip_nulls(child)))
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.into_iter().map(strip_nulls).collect()),
        other => other,
    }
}

fn routing_value(routing: &Routing) -> Value {
    serde_json::to_value(routing)
        .map(strip_nulls)
        .unwrap_or_else(|_| Value::Object(Map::new()))
}

fn todo_file(vault: &Path, name: &str) -> Result<PathBuf, SettingsFailure> {
    let directory = aidp_tickets::state_access::state_dir(vault)
        .map_err(|error| failure(ApiStatus::Internal, format!("{error:#}")))?;
    Ok(directory.join(name))
}

fn parse_document(file: &Path, text: &str) -> Result<serde_yaml::Value, SettingsFailure> {
    let name = file
        .file_name()
        .map(|name| name.to_string_lossy().to_string());
    let unreadable = |detail: String| {
        failure(
            ApiStatus::Conflict,
            format!(
                "{} cannot be edited: {detail}",
                name.clone().unwrap_or_default()
            ),
        )
    };
    match serde_yaml::from_str::<serde_yaml::Value>(text) {
        Ok(serde_yaml::Value::Null) => Ok(serde_yaml::Value::Mapping(Default::default())),
        Ok(document) if document.is_mapping() => Ok(document),
        Ok(_) => Err(unreadable("the top level is not a mapping".to_string())),
        Err(error) => Err(unreadable(error.to_string())),
    }
}

fn persist(file: &Path, text: &str) -> Result<(), SettingsFailure> {
    let io = |error: std::io::Error| failure(ApiStatus::Io, error);
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent).map_err(io)?;
    }
    aidp_util::fs::write_atomic(file, text.as_bytes()).map_err(io)
}

/// The patched text when it parses back to `expected`, else `expected` serialized whole.
fn verified_text(
    patched: Option<String>,
    expected: &serde_yaml::Value,
) -> Result<String, SettingsFailure> {
    if let Some(text) = patched {
        let same = serde_yaml::from_str::<serde_yaml::Value>(&text)
            .map(|parsed| &parsed == expected)
            .unwrap_or(false);
        if same {
            return Ok(text);
        }
    }
    serde_yaml::to_string(expected).map_err(|error| failure(ApiStatus::Internal, error))
}

fn write_budget(vault: &Path, body: &Value) -> Outcome {
    let (edits, issues) = budget_edits(body);
    if !issues.is_empty() {
        return Err(SettingsFailure::Issues(issues));
    }
    let file = todo_file(vault, CONFIG_FILE)?;
    let _guard = config::lock_updates();
    let text = read_text(&file, config::default_yaml())?;
    let original = parse_document(&file, &text)?;
    let mut document = original.clone();
    for edit in &edits {
        apply_to_value(&mut document, &edit.path, edit.value.as_ref());
    }
    let changed = document != original;
    if changed {
        let updated = verified_text(patch_leaves(&text, &edits), &document)?;
        serde_yaml::from_str::<Config>(&updated).map_err(|error| {
            failure(
                ApiStatus::Conflict,
                format!("{CONFIG_FILE} would not load: {error}"),
            )
        })?;
        persist(&file, &updated)?;
    }
    Ok((
        to_json(&BudgetSettings::from(&config::load(vault)))?,
        changed,
    ))
}

fn budget_edits(body: &Value) -> (Vec<LeafEdit>, Vec<SettingIssue>) {
    let (mut edits, mut issues) = (Vec::new(), Vec::new());
    walk_budget(&mut Vec::new(), body, &mut edits, &mut issues);
    (edits, issues)
}

fn walk_budget(
    prefix: &mut Vec<String>,
    value: &Value,
    edits: &mut Vec<LeafEdit>,
    issues: &mut Vec<SettingIssue>,
) {
    let Some(object) = value.as_object() else {
        issues.push(SettingIssue::new(prefix.join("."), "must be an object"));
        return;
    };
    for (key, child) in object {
        prefix.push(key.clone());
        let same_path = |path: &[&str]| {
            path.iter()
                .map(|part| part.to_string())
                .eq(prefix.iter().cloned())
        };
        let is_parent = |path: &[&str]| {
            path.len() > prefix.len()
                && path
                    .iter()
                    .zip(prefix.iter())
                    .all(|(left, right)| left == right)
        };
        if let Some(field) = BUDGET_FIELDS.iter().find(|field| same_path(field.path)) {
            match check_field(field.kind, child) {
                Ok(checked) => edits.push(LeafEdit {
                    path: prefix.clone(),
                    value: checked,
                }),
                Err(message) => issues.push(SettingIssue::new(field.dotted(), message)),
            }
        } else if BUDGET_FIELDS.iter().any(|field| is_parent(field.path)) {
            walk_budget(prefix, child, edits, issues);
        } else {
            issues.push(SettingIssue::new(prefix.join("."), "unknown setting"));
        }
        prefix.pop();
    }
}

fn yaml_of(value: &Value) -> Result<Option<serde_yaml::Value>, String> {
    serde_yaml::to_value(value)
        .map(Some)
        .map_err(|error| error.to_string())
}

fn check_field(kind: FieldKind, value: &Value) -> Result<Option<serde_yaml::Value>, String> {
    let number = value.as_f64();
    match kind {
        FieldKind::OptionalPercent if value.is_null() => Ok(None),
        FieldKind::OptionalPercent => match number {
            Some(percent) if percent > 0.0 && percent <= MAX_PERCENT => yaml_of(value),
            _ => Err(format!(
                "must be a number above 0 and at most {MAX_PERCENT}, or null"
            )),
        },
        _ if value.is_null() => Err("must not be null".to_string()),
        FieldKind::Bool => value
            .as_bool()
            .map(|flag| Some(serde_yaml::Value::Bool(flag)))
            .ok_or_else(|| "must be true or false".to_string()),
        FieldKind::Fraction => match number {
            Some(fraction) if fraction > 0.0 && fraction <= 1.0 => yaml_of(value),
            _ => Err("must be a fraction above 0 and at most 1 (0.8 = 80 %)".to_string()),
        },
        FieldKind::UnitInterval => match number {
            Some(fraction) if (0.0..=1.0).contains(&fraction) => yaml_of(value),
            _ => Err("must be a fraction between 0 and 1".to_string()),
        },
        FieldKind::NonNegative => match number {
            Some(amount) if amount >= 0.0 => yaml_of(value),
            _ => Err("must be a number of 0 or more".to_string()),
        },
        FieldKind::Count(min, max) => match value.as_u64() {
            Some(count) if (min..=max).contains(&count) => yaml_of(value),
            _ => Err(format!("must be a whole number between {min} and {max}")),
        },
        FieldKind::Tokens => check_tokens(value),
        FieldKind::Choice(words) => {
            match value.as_str().map(|text| text.trim().to_ascii_lowercase()) {
                Some(word) if words.contains(&word.as_str()) => {
                    Ok(Some(serde_yaml::Value::String(word)))
                }
                _ => Err(format!("must be one of {}", words.join(", "))),
            }
        }
        FieldKind::ClockTime => match value.as_str().map(str::trim) {
            Some(time) if parse_hhmm(time).is_some() => {
                Ok(Some(serde_yaml::Value::String(time.to_string())))
            }
            _ => Err("must be a local time written HH:MM".to_string()),
        },
    }
}

fn check_tokens(value: &Value) -> Result<Option<serde_yaml::Value>, String> {
    let refused = || "must be a token count: a number, or text such as 3M or 500k".to_string();
    let amount = match value {
        Value::Number(_) => value
            .as_f64()
            .filter(|count| count.is_finite() && *count >= 0.0)
            .map(|count| TokenAmount(count.round() as u64)),
        Value::String(text) => TokenAmount::parse(text),
        _ => None,
    }
    .ok_or_else(refused)?;
    match value.as_str().map(str::trim) {
        Some(text)
            if text
                .chars()
                .any(|character| character.is_ascii_alphabetic()) =>
        {
            Ok(Some(serde_yaml::Value::String(text.to_string())))
        }
        _ => Ok(Some(serde_yaml::Value::Number(amount.0.into()))),
    }
}

fn string_list(value: &Value) -> Option<Vec<&str>> {
    value
        .as_array()?
        .iter()
        .map(|item| item.as_str().filter(|text| !text.trim().is_empty()))
        .collect()
}

fn blank(value: &Value) -> bool {
    value.as_str().is_none_or(|text| text.trim().is_empty())
}

fn normalize_defaults(value: &Value, issues: &mut Vec<SettingIssue>) -> Value {
    let Some(object) = value.as_object() else {
        issues.push(SettingIssue::new(KEY_DEFAULTS, "must be an object"));
        return Value::Null;
    };
    let mut result = Map::new();
    for (key, child) in object {
        let path = format!("{KEY_DEFAULTS}.{key}");
        if child.is_null() && DEFAULTS_KEYS.contains(&key.as_str()) {
            continue;
        }
        if !DEFAULTS_KEYS.contains(&key.as_str()) {
            issues.push(SettingIssue::new(path, "unknown setting"));
        } else if serde_json::from_value::<Track>(child.clone()).is_err() {
            issues.push(SettingIssue::new(
                path,
                format!("must be one of {TRACK_NAMES}"),
            ));
        } else {
            result.insert(key.clone(), child.clone());
        }
    }
    Value::Object(result)
}

fn normalize_rule(index: usize, entry: &Value, issues: &mut Vec<SettingIssue>) -> Option<Value> {
    let prefix = format!("{KEY_RULES}[{index}]");
    let Some(object) = entry.as_object() else {
        issues.push(SettingIssue::new(prefix, "must be an object"));
        return None;
    };
    let before = issues.len();
    for key in object.keys() {
        if ![KEY_MATCH, KEY_SERVICE, KEY_ROUTE].contains(&key.as_str()) {
            issues.push(SettingIssue::new(
                format!("{prefix}.{key}"),
                "unknown setting",
            ));
        }
    }
    let service = match (object.get(KEY_SERVICE), object.get(KEY_ROUTE)) {
        (Some(_), Some(_)) => {
            issues.push(SettingIssue::new(
                format!("{prefix}.{KEY_ROUTE}"),
                "give either service or route, not both",
            ));
            None
        }
        (Some(name), None) | (None, Some(name)) if !blank(name) => name.as_str().map(str::trim),
        _ => {
            issues.push(SettingIssue::new(
                format!("{prefix}.{KEY_SERVICE}"),
                "must name a route target",
            ));
            None
        }
    };
    let criteria = normalize_criteria(&prefix, object.get(KEY_MATCH), issues);
    if issues.len() > before {
        return None;
    }
    let rule = serde_json::from_value::<Rule>(json!({ KEY_MATCH: criteria, KEY_SERVICE: service }));
    match rule {
        Ok(rule) => serde_json::to_value(rule).ok().map(strip_nulls),
        Err(error) => {
            issues.push(SettingIssue::new(prefix, error.to_string()));
            None
        }
    }
}

fn normalize_criteria(
    prefix: &str,
    value: Option<&Value>,
    issues: &mut Vec<SettingIssue>,
) -> Value {
    let path = format!("{prefix}.{KEY_MATCH}");
    let Some(object) = value.and_then(Value::as_object) else {
        issues.push(SettingIssue::new(path, "must be an object"));
        return Value::Null;
    };
    let mut result = Map::new();
    for (key, child) in object {
        let here = format!("{path}.{key}");
        if child.is_null() {
            continue;
        }
        if CRITERIA_TEXT_KEYS.contains(&key.as_str()) {
            match child
                .as_str()
                .map(str::trim)
                .filter(|text| !text.is_empty())
            {
                Some(text) if key == "summary_regex" && summary_regex_error(text).is_some() => {
                    issues.push(SettingIssue::new(here, "not a valid regular expression"));
                }
                Some(text) => {
                    result.insert(key.clone(), Value::String(text.to_string()));
                }
                None => issues.push(SettingIssue::new(here, "must be a non-empty text")),
            }
        } else if CRITERIA_LIST_KEYS.contains(&key.as_str()) {
            match string_list(child) {
                Some(items) if !items.is_empty() => {
                    let trimmed: Vec<Value> = items.iter().map(|item| json!(item.trim())).collect();
                    result.insert(key.clone(), Value::Array(trimmed));
                }
                _ => issues.push(SettingIssue::new(
                    here,
                    "must be a non-empty list of non-empty texts",
                )),
            }
        } else {
            issues.push(SettingIssue::new(here, "unknown criterion"));
        }
    }
    if result.is_empty() && !issues.iter().any(|known| known.path.starts_with(&path)) {
        issues.push(SettingIssue::new(path, "must set at least one criterion"));
    }
    Value::Object(result)
}

fn normalize_repo(name: &str, entry: &Value, issues: &mut Vec<SettingIssue>) -> Option<Value> {
    let prefix = format!("{KEY_REPOS}.{name}");
    let Some(object) = entry.as_object() else {
        issues.push(SettingIssue::new(prefix, "must be an object"));
        return None;
    };
    let before = issues.len();
    let mut result = Map::new();
    for (key, child) in object {
        let path = format!("{prefix}.{key}");
        if child.is_null() && REPO_KEYS.contains(&key.as_str()) {
            continue;
        }
        if !REPO_KEYS.contains(&key.as_str()) {
            issues.push(SettingIssue::new(path, "unknown setting"));
        } else if key == KEY_TRACK {
            if serde_json::from_value::<Track>(child.clone()).is_ok() {
                result.insert(key.clone(), child.clone());
            } else {
                issues.push(SettingIssue::new(
                    path,
                    format!("must be one of {TRACK_NAMES}"),
                ));
            }
        } else if key == KEY_ROUTE {
            match child.as_str().and_then(BudgetRoute::parse) {
                Some(route) => {
                    result.insert(key.clone(), json!(route.as_str()));
                }
                None => issues.push(SettingIssue::new(
                    path,
                    format!("must be {}", route_names()),
                )),
            }
        } else if blank(child) {
            issues.push(SettingIssue::new(path, "must be a non-empty text"));
        } else if let Some(text) = child.as_str() {
            result.insert(key.clone(), json!(text.trim()));
        }
    }
    if issues.len() > before {
        return None;
    }
    let route = serde_json::from_value::<RepoRoute>(Value::Object(result));
    route
        .ok()
        .and_then(|route| serde_json::to_value(route).ok())
        .map(strip_nulls)
}

fn normalize_routing(body: &Value) -> Result<Vec<(&'static str, Value)>, Vec<SettingIssue>> {
    let mut issues = Vec::new();
    let Some(object) = body.as_object() else {
        return Err(vec![SettingIssue::new(
            "",
            "the body must be a JSON object",
        )]);
    };
    for key in object.keys() {
        if !ROUTING_SECTIONS.contains(&key.as_str()) {
            issues.push(SettingIssue::new(key.clone(), "unknown section"));
        }
    }
    let mut sections = Vec::new();
    if let Some(value) = object.get(KEY_DEFAULTS) {
        sections.push((KEY_DEFAULTS, normalize_defaults(value, &mut issues)));
    }
    if let Some(value) = object.get(KEY_RULES) {
        match value.as_array() {
            Some(entries) => {
                let rules = entries
                    .iter()
                    .enumerate()
                    .filter_map(|(index, entry)| normalize_rule(index, entry, &mut issues))
                    .collect();
                sections.push((KEY_RULES, Value::Array(rules)));
            }
            None => issues.push(SettingIssue::new(KEY_RULES, "must be a list")),
        }
    }
    if let Some(value) = object.get(KEY_REPOS) {
        match value.as_object() {
            Some(entries) => {
                let mut repos = Map::new();
                for (name, entry) in entries {
                    if name.trim().is_empty() {
                        issues.push(SettingIssue::new(KEY_REPOS, "a route target needs a name"));
                    } else if let Some(normalized) = normalize_repo(name.trim(), entry, &mut issues)
                    {
                        repos.insert(name.trim().to_string(), normalized);
                    }
                }
                sections.push((KEY_REPOS, Value::Object(repos)));
            }
            None => issues.push(SettingIssue::new(KEY_REPOS, "must be an object")),
        }
    }
    if issues.is_empty() {
        Ok(sections)
    } else {
        Err(issues)
    }
}

/// Rewrites top-level sections of a YAML file: `None` drops a section.
fn rewrite_sections(
    file: &Path,
    default_text: &str,
    changes: &[(&str, Option<serde_yaml::Value>)],
) -> Result<(), SettingsFailure> {
    let text = read_text(file, default_text)?;
    let mut document = parse_document(file, &text)?;
    let mut updated = text;
    for (key, value) in changes {
        let rendered = value
            .as_ref()
            .map(|value| {
                let mut single = serde_yaml::Mapping::new();
                single.insert(serde_yaml::Value::String((*key).to_string()), value.clone());
                serde_yaml::to_string(&single)
            })
            .transpose()
            .map_err(|error| failure(ApiStatus::Internal, error))?;
        updated = replace_section(&updated, key, rendered.as_deref());
        apply_to_value(&mut document, &[(*key).to_string()], value.as_ref());
    }
    persist(file, &verified_text(Some(updated), &document)?)
}

fn write_routing(vault: &Path, body: &Value) -> Outcome {
    let sections = normalize_routing(body).map_err(SettingsFailure::Issues)?;
    let file = todo_file(vault, ROUTING_FILE)?;
    let _guard = config::lock_updates();
    ensure_routing_readable(&file)?;
    let current = routing_value(&config::load_routing(vault));
    let mut changes = Vec::new();
    for (key, normalized) in sections {
        if current.get(key) != Some(&normalized) {
            let value = serde_yaml::to_value(&normalized)
                .map_err(|error| failure(ApiStatus::Internal, error))?;
            changes.push((key, Some(value)));
        }
    }
    let changed = !changes.is_empty();
    if changed {
        rewrite_sections(&file, "", &changes)?;
    }
    Ok((routing_value(&config::load_routing(vault)), changed))
}

fn normalize_models(body: &Value) -> Result<ModelPolicy, Vec<SettingIssue>> {
    let mut issues = Vec::new();
    let mut policy = ModelPolicy::new();
    let Some(object) = body
        .as_object()
        .filter(|object| object.contains_key(KEY_MODELS))
    else {
        return Err(vec![SettingIssue::new(
            KEY_MODELS,
            "the body must be an object with a models key",
        )]);
    };
    for key in object.keys().filter(|key| key.as_str() != KEY_MODELS) {
        issues.push(SettingIssue::new(key.clone(), "unknown setting"));
    }
    let routes = &object[KEY_MODELS];
    if routes.is_null() {
        return if issues.is_empty() {
            Ok(policy)
        } else {
            Err(issues)
        };
    }
    let Some(routes) = routes.as_object() else {
        issues.push(SettingIssue::new(KEY_MODELS, "must be an object of routes"));
        return Err(issues);
    };
    for (route, stages) in routes {
        let route_path = format!("{KEY_MODELS}.{route}");
        let Some(known) = BudgetRoute::parse(route) else {
            issues.push(SettingIssue::new(
                route_path,
                format!("unknown route, expected {}", route_names()),
            ));
            continue;
        };
        let Some(stages) = stages.as_object() else {
            issues.push(SettingIssue::new(route_path, "must be an object of stages"));
            continue;
        };
        for (stage, tier) in stages {
            let path = format!("{route_path}.{stage}");
            let valid_stage = !stage.is_empty()
                && stage
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
            if !valid_stage {
                issues.push(SettingIssue::new(path, "not a stage id"));
                continue;
            }
            match serde_json::from_value::<ModelTier>(tier.clone()) {
                Ok(tier) => {
                    policy
                        .entry(known.as_str().to_string())
                        .or_default()
                        .insert(stage.clone(), tier);
                }
                Err(_) => issues.push(SettingIssue::new(
                    path,
                    "must be low, medium, high or fabulous",
                )),
            }
        }
    }
    if issues.is_empty() {
        Ok(policy)
    } else {
        Err(issues)
    }
}

fn write_models(vault: &Path, body: &Value) -> Outcome {
    let policy = normalize_models(body).map_err(SettingsFailure::Issues)?;
    let file = todo_file(vault, CONFIG_FILE)?;
    let _guard = config::lock_updates();
    let changed = load_policy(&todo_file(vault, CONFIG_FILE)?) != policy;
    if changed {
        let value = (!policy.is_empty())
            .then(|| serde_yaml::to_value(&policy))
            .transpose()
            .map_err(|error| failure(ApiStatus::Internal, error))?;
        rewrite_sections(&file, config::default_yaml(), &[(KEY_MODELS, value)])?;
    }
    Ok((
        to_json(&ModelsSettings::new(load_policy(&todo_file(
            vault,
            CONFIG_FILE,
        )?)))?,
        changed,
    ))
}

/// The settings in force (the file passed through the accessors), as stored, their defaults, ranges and unknown keys.
fn system_reply(vault: &Path) -> Result<Value, SettingsFailure> {
    let stored = config::load(vault).system();
    Ok(json!({
        KEY_SYSTEM: to_json(&stored.effective())?,
        "stored": to_json(&stored)?,
        KEY_DEFAULTS: to_json(&SystemSettings::default())?,
        "limits": limits_json(),
        "unknown": config::unknown_system_settings(vault),
    }))
}

/// The range of every numeric setting, nested like `system`.
fn limits_json() -> Value {
    let mut root = Map::new();
    for entry in LIMITS {
        let leaf = match entry.limit {
            Limit::Whole(bound) => json!({ KEY_MIN: bound.min, KEY_MAX: bound.max }),
            Limit::Real { min, max } => json!({ KEY_MIN: min, KEY_MAX: max }),
        };
        let Some((last, parents)) = entry.path.split_last() else {
            continue;
        };
        let mut node = &mut root;
        for key in parents {
            node = node
                .entry(*key)
                .or_insert_with(|| Value::Object(Map::new()))
                .as_object_mut()
                .expect("limits parents are objects");
        }
        node.insert((*last).to_string(), leaf);
    }
    Value::Object(root)
}

/// Reports every number of `patch` outside its range; ratios have their own check.
fn check_limits(patch: &Value, issues: &mut Vec<SettingIssue>) {
    for entry in LIMITS {
        let path = entry.path.join(".");
        if SYSTEM_RATIO_PATHS.contains(&path.as_str()) {
            continue;
        }
        let Some(Value::Number(number)) =
            entry.path.iter().try_fold(patch, |node, key| node.get(key))
        else {
            continue;
        };
        // Negative and above-max values get their own message below or in `walk_numbers`.
        if let Limit::Whole(bound) = entry.limit {
            let fraction = number.as_u64().is_none()
                && number
                    .as_f64()
                    .is_some_and(|value| value >= 0.0 && value <= bound.max as f64);
            if fraction {
                issues.push(SettingIssue::new(path, "must be a whole number"));
                continue;
            }
        }
        let above = match entry.limit {
            Limit::Whole(bound) => number.as_u64().map_or_else(
                || {
                    number
                        .as_f64()
                        .is_some_and(|value| value > bound.max as f64)
                },
                |value| value > bound.max,
            ),
            Limit::Real { max, .. } => number.as_f64().is_some_and(|value| value > max),
        };
        let below = match entry.limit {
            Limit::Whole(bound) => number.as_u64().is_some_and(|value| value < bound.min),
            Limit::Real { min, .. } => number
                .as_f64()
                .is_some_and(|value| value >= 0.0 && value < min),
        };
        if below {
            let min = match entry.limit {
                Limit::Whole(bound) => bound.min.to_string(),
                Limit::Real { min, .. } => min.to_string(),
            };
            issues.push(SettingIssue::new(
                path.clone(),
                format!("must be at least {min}"),
            ));
        }
        if above {
            let max = match entry.limit {
                Limit::Whole(bound) => bound.max.to_string(),
                Limit::Real { max, .. } => max.to_string(),
            };
            issues.push(SettingIssue::new(path, format!("must be at most {max}")));
        }
    }
}

/// Reports every key of `received` that `current` does not have; objects recurse.
fn unknown_system_keys(
    prefix: &mut Vec<String>,
    received: &Value,
    current: &Value,
    issues: &mut Vec<SettingIssue>,
) {
    let (Some(received), Some(current)) = (received.as_object(), current.as_object()) else {
        return;
    };
    for (key, child) in received {
        prefix.push(key.clone());
        match current.get(key) {
            None => issues.push(SettingIssue::new(prefix.join("."), "unknown setting")),
            Some(known) if known.is_object() && !child.is_object() => {
                issues.push(SettingIssue::new(prefix.join("."), "must be an object"));
            }
            Some(known) => unknown_system_keys(prefix, child, known, issues),
        }
        prefix.pop();
    }
}

fn walk_numbers(prefix: &mut Vec<String>, value: &Value, issues: &mut Vec<SettingIssue>) {
    match value {
        Value::Object(object) => {
            for (key, child) in object {
                prefix.push(key.clone());
                walk_numbers(prefix, child, issues);
                prefix.pop();
            }
        }
        Value::Number(number) if number.as_f64().is_none_or(|n| !n.is_finite() || n < 0.0) => {
            issues.push(SettingIssue::new(prefix.join("."), MESSAGE_NEGATIVE));
        }
        _ => {}
    }
}

/// Value rules of a `system` patch; `programs` may only be echoed unchanged, raw or effective.
fn validate_system_values(
    patch: &Value,
    current: &Value,
    effective: &Value,
    issues: &mut Vec<SettingIssue>,
) {
    if let Some(programs) = patch
        .get(SYSTEM_READ_ONLY_SECTION)
        .and_then(Value::as_object)
    {
        for (key, value) in programs {
            let echoed = |source: &Value| {
                source
                    .get(SYSTEM_READ_ONLY_SECTION)
                    .and_then(|c| c.get(key))
                    == Some(value)
            };
            if !echoed(current) && !echoed(effective) {
                issues.push(SettingIssue::new(
                    format!("{SYSTEM_READ_ONLY_SECTION}.{key}"),
                    "read-only over HTTP: edit config.yaml",
                ));
            }
        }
    }
    walk_numbers(&mut Vec::new(), patch, issues);
    check_limits(patch, issues);
    for path in SYSTEM_RATIO_PATHS {
        let found = path
            .split('.')
            .try_fold(patch, |node, key| node.get(key))
            .and_then(Value::as_f64);
        if found.is_some_and(|ratio| !(0.0..=1.0).contains(&ratio)) {
            issues.push(SettingIssue::new(path, MESSAGE_RATIO));
        }
    }
    let Some(agents) = patch.get(SECTION_AGENTS) else {
        return;
    };
    for field in AGENT_MODEL_FIELDS {
        if agents
            .get(field)
            .and_then(Value::as_str)
            .is_some_and(|name| !is_model_name(name))
        {
            issues.push(SettingIssue::new(
                format!("{SECTION_AGENTS}.{field}"),
                MESSAGE_MODEL_NAME,
            ));
        }
    }
    if agents
        .get(AGENT_EMBEDDING_FIELD)
        .and_then(Value::as_str)
        .is_some_and(|name| !is_folder_name(name))
    {
        issues.push(SettingIssue::new(
            format!("{SECTION_AGENTS}.{AGENT_EMBEDDING_FIELD}"),
            MESSAGE_FOLDER_NAME,
        ));
    }
}

fn normalize_system(
    body: &Value,
    current: &Value,
    effective: &Value,
) -> Result<SystemSettings, Vec<SettingIssue>> {
    let Some(patch) = body
        .as_object()
        .and_then(|object| object.get(KEY_SYSTEM))
        .filter(|patch| patch.is_object())
    else {
        return Err(vec![SettingIssue::new(
            KEY_SYSTEM,
            "the body must be an object with a system object",
        )]);
    };
    let mut issues: Vec<SettingIssue> = body
        .as_object()
        .into_iter()
        .flat_map(|object| object.keys())
        .filter(|key| key.as_str() != KEY_SYSTEM)
        .map(|key| SettingIssue::new(key.clone(), "unknown setting"))
        .collect();
    unknown_system_keys(&mut vec![], patch, current, &mut issues);
    if issues.is_empty() {
        validate_system_values(patch, current, effective, &mut issues);
    }
    if !issues.is_empty() {
        return Err(issues);
    }
    let mut writable = patch.clone();
    if let Some(object) = writable.as_object_mut() {
        object.remove(SYSTEM_READ_ONLY_SECTION);
    }
    let mut merged = current.clone();
    merge_json(&mut merged, &writable);
    let settings = serde_json::from_value::<SystemSettings>(merged)
        .map_err(|error| vec![SettingIssue::new(KEY_SYSTEM, error.to_string())])?;
    let touched = patch.get(SECTION_MEMORY).is_some_and(|memory| {
        memory.get("markdown_max_chars").is_some() || memory.get(MEMORY_OVERLAP_FIELD).is_some()
    });
    if touched
        && settings.memory.markdown_overlap_chars as u64
            >= settings.memory.markdown_max_chars() as u64
    {
        return Err(vec![SettingIssue::new(
            format!("{SECTION_MEMORY}.{MEMORY_OVERLAP_FIELD}"),
            "must be smaller than markdown_max_chars",
        )]);
    }
    Ok(settings)
}

fn write_system(vault: &Path, body: &Value) -> Outcome {
    let file = todo_file(vault, CONFIG_FILE)?;
    let _guard = config::lock_updates();
    ensure_config_readable(&file)?;
    let before = config::load(vault).system();
    let before_json = to_json(&before)?;
    let effective_json = to_json(&before.effective())?;
    let updated =
        normalize_system(body, &before_json, &effective_json).map_err(SettingsFailure::Issues)?;
    let after_json = to_json(&updated)?;
    let mut changes = Vec::new();
    for key in SYSTEM_SECTIONS {
        if before_json.get(key) != after_json.get(key) {
            let value = serde_yaml::to_value(&after_json[key])
                .map_err(|error| failure(ApiStatus::Internal, error))?;
            changes.push((key, Some(value)));
        }
    }
    let changed = !changes.is_empty();
    if changed {
        rewrite_sections(&file, config::default_yaml(), &changes)?;
    }
    let restart = before_json.get(SYSTEM_RESTART_SECTION) != after_json.get(SYSTEM_RESTART_SECTION)
        || before_json[SECTION_AGENTS].get(AGENT_EMBEDDING_FIELD)
            != after_json[SECTION_AGENTS].get(AGENT_EMBEDDING_FIELD);
    config::apply_system_settings(vault);
    let mut reply = system_reply(vault)?;
    if let Some(object) = reply.as_object_mut() {
        object.insert(KEY_RELOAD_REQUIRED.to_string(), Value::Bool(restart));
    }
    Ok((reply, changed))
}

#[cfg(test)]
#[path = "../tests/unit/settings_routes_tests.rs"]
mod tests;
