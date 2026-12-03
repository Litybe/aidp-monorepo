//! `/api/settings/general`: the general keys of `~/.aidp/config.json`. Precedence for each:
//! environment variable (when set) > config.json > built-in default. The call sites of the
//! daemon read through [`stored`] and the typed readers below.

use std::path::Path;
use std::sync::Mutex;

use serde_json::{json, Map, Value};
use tiny_http::Method;

use crate::models::constants::general_settings::*;
use crate::models::constants::settings::SETTINGS_SEGMENT;
use crate::models::enums::{ApiStatus, ProviderSettingsFailure};
use crate::provider_config_file::{
    config_file, load_document, require_config_file, write_document,
};

static WRITE_LOCK: Mutex<()> = Mutex::new(());

#[derive(Clone, Copy)]
enum Kind {
    Path,
    PathList,
    OriginList,
    Int((u64, u64)),
    Float((f64, f64)),
    Bool,
    Mode,
}

/// Every key: dotted name, the env variable that overrides it, its kind.
const FIELDS: [(&str, Option<&str>, Kind); 9] = [
    (KEY_VAULT, Some(ENV_VAULT), Kind::Path),
    (KEY_CLONE_ROOT, None, Kind::Path),
    (KEY_ALLOWED_ROOTS, Some(ENV_ALLOWED_ROOTS), Kind::PathList),
    (
        KEY_ALLOWED_ORIGINS,
        Some(ENV_ALLOWED_ORIGINS),
        Kind::OriginList,
    ),
    (
        KEY_MAX_CHAIN_DEPTH,
        Some(ENV_MAX_CHAIN_DEPTH),
        Kind::Int(CHAIN_DEPTH_RANGE),
    ),
    (
        KEY_AUTOMATION_MAX_UTILIZATION,
        Some(ENV_MAX_UTILIZATION),
        Kind::Float(UTILIZATION_RANGE),
    ),
    (KEY_AUTO_CLOSE, None, Kind::Bool),
    (KEY_MAX_PARALLEL, None, Kind::Int(MAX_PARALLEL_RANGE)),
    (KEY_PERMISSION_MODE, None, Kind::Mode),
];

/// Keys listed under `defaults` in the reply.
const DEFAULTED_KEYS: [&str; 5] = [
    KEY_MAX_CHAIN_DEPTH,
    KEY_AUTOMATION_MAX_UTILIZATION,
    KEY_MAX_PARALLEL,
    KEY_AUTO_CLOSE,
    KEY_PERMISSION_MODE,
];

fn default_of(key: &str) -> Value {
    match key {
        KEY_MAX_CHAIN_DEPTH => json!(DEFAULT_MAX_CHAIN_DEPTH),
        KEY_AUTOMATION_MAX_UTILIZATION => json!(DEFAULT_MAX_UTILIZATION),
        KEY_MAX_PARALLEL => json!(DEFAULT_MAX_PARALLEL),
        KEY_PERMISSION_MODE => json!(DEFAULT_PERMISSION_MODE),
        KEY_ALLOWED_ROOTS | KEY_ALLOWED_ORIGINS => json!([]),
        _ => Value::Null,
    }
}

fn get<'a>(document: &'a Value, key: &str) -> Option<&'a Value> {
    key.split('.')
        .try_fold(document, |node, part| node.get(part))
        .filter(|value| !value.is_null())
}

fn set(document: &mut Value, key: &str, value: Value) {
    let parts: Vec<&str> = key.split('.').collect();
    let (last, parents) = parts.split_last().expect("a key has a part");
    let mut node = document;
    for part in parents {
        if !node.get(*part).is_some_and(Value::is_object) {
            node[*part] = json!({});
        }
        node = &mut node[*part];
    }
    if value.is_null() {
        node.as_object_mut().map(|map| map.remove(*last));
    } else {
        node[*last] = value;
    }
}

fn tidy(document: &mut Value) {
    for section in [SECTION_DAEMON, SECTION_SESSIONS] {
        if document
            .get(section)
            .is_some_and(|v| v.as_object().is_some_and(Map::is_empty))
        {
            document.as_object_mut().map(|map| map.remove(section));
        }
    }
}

/// `Ok(true)` when `value` is acceptable for `kind` (null always is).
fn valid(kind: Kind, value: &Value) -> Result<(), String> {
    let text_ok = |v: &Value, absolute: bool| {
        v.as_str().is_some_and(|s| {
            if absolute {
                Path::new(s).is_absolute()
            } else {
                s.starts_with("http://") || s.starts_with("https://")
            }
        })
    };
    let list_ok = |absolute: bool| {
        value
            .as_array()
            .is_some_and(|items| items.iter().all(|item| text_ok(item, absolute)))
    };
    let range = |low: f64, high: f64| format!("{MESSAGE_RANGE} {low} and {high}");
    match kind {
        _ if value.is_null() => Ok(()),
        Kind::Path if text_ok(value, true) => Ok(()),
        Kind::Path => Err(MESSAGE_ABSOLUTE_PATH.into()),
        Kind::PathList if list_ok(true) => Ok(()),
        Kind::PathList => Err(MESSAGE_PATH_LIST.into()),
        Kind::OriginList if list_ok(false) => Ok(()),
        Kind::OriginList => Err(MESSAGE_ORIGIN_LIST.into()),
        Kind::Int((low, high)) if value.as_u64().is_some_and(|n| (low..=high).contains(&n)) => {
            Ok(())
        }
        Kind::Int((low, high)) => Err(range(low as f64, high as f64)),
        Kind::Float((low, high)) if value.as_f64().is_some_and(|n| (low..=high).contains(&n)) => {
            Ok(())
        }
        Kind::Float((low, high)) => Err(range(low, high)),
        Kind::Bool if value.is_boolean() => Ok(()),
        Kind::Bool => Err(MESSAGE_BOOL.into()),
        Kind::Mode
            if value
                .as_str()
                .is_some_and(|m| PERMISSION_MODES.contains(&m)) =>
        {
            Ok(())
        }
        Kind::Mode => Err(MESSAGE_PERMISSION_MODE.into()),
    }
}

fn from_env(kind: Kind, raw: &str) -> Option<Value> {
    match kind {
        Kind::Path | Kind::Mode => Some(json!(raw)),
        Kind::PathList => Some(json!(std::env::split_paths(raw)
            .map(|p| p.to_string_lossy().into_owned())
            .collect::<Vec<_>>())),
        Kind::OriginList => Some(json!(raw
            .split(',')
            .map(str::trim)
            .filter(|o| !o.is_empty())
            .collect::<Vec<_>>())),
        Kind::Int(_) => raw.trim().parse::<u64>().ok().map(Value::from),
        Kind::Float(_) => raw.trim().parse::<f64>().ok().map(Value::from),
        Kind::Bool => raw.trim().parse::<bool>().ok().map(Value::from),
    }
}

fn view(document: &Value, env: &dyn Fn(&str) -> Option<String>) -> Value {
    let (mut values, mut effective, mut defaults) = (json!({}), json!({}), json!({}));
    let mut overridden = Map::new();
    for (key, env_name, kind) in FIELDS {
        let stored = get(document, key).cloned().unwrap_or(Value::Null);
        let from_env = env_name
            .and_then(|name| {
                env(name)
                    .filter(|raw| !raw.is_empty())
                    .map(|raw| (name, raw))
            })
            .map(|(name, raw)| (name, from_env(kind, &raw)));
        let mut chosen = if stored.is_null() {
            default_of(key)
        } else {
            stored.clone()
        };
        if let Some((name, parsed)) = from_env {
            overridden.insert(key.to_string(), json!(name));
            if let Some(parsed) = parsed {
                chosen = parsed;
            }
        }
        set_keep_null(&mut values, key, stored);
        set_keep_null(&mut effective, key, chosen);
        if DEFAULTED_KEYS.contains(&key) {
            set_keep_null(&mut defaults, key, default_of(key));
        }
    }
    json!({
        "values": values,
        "effective": effective,
        "env": overridden,
        "defaults": defaults,
        "restart": RESTART_KEYS,
    })
}

/// Like [`set`] but a null stays as a null leaf.
fn set_keep_null(document: &mut Value, key: &str, value: Value) {
    match key.split_once('.') {
        None => document[key] = value,
        Some((section, field)) => {
            if !document.get(section).is_some_and(Value::is_object) {
                document[section] = json!({});
            }
            document[section][field] = value;
        }
    }
}

fn invalid(issues: Vec<(String, String)>) -> (u16, Value) {
    let issues: Vec<Value> = issues
        .into_iter()
        .map(|(key, message)| json!({ "key": key, "message": message }))
        .collect();
    (
        ApiStatus::BadRequest.status(),
        json!({ "error": MESSAGE_INVALID, "code": CODE_INVALID, "issues": issues }),
    )
}

/// Merges `body` into `document`; the refused values, by dotted key, when there are any.
fn merge(document: &mut Value, body: &Value) -> Result<(), Vec<(String, String)>> {
    let Some(map) = body.as_object() else {
        return Err(vec![(String::new(), MESSAGE_NOT_OBJECT.into())]);
    };
    let mut issues = Vec::new();
    let mut updates: Vec<(&str, Value)> = Vec::new();
    let mut flat: Vec<(String, &Value)> = Vec::new();
    for (name, value) in map {
        if [SECTION_DAEMON, SECTION_SESSIONS].contains(&name.as_str()) {
            match value.as_object() {
                Some(inner) => flat.extend(inner.iter().map(|(k, v)| (format!("{name}.{k}"), v))),
                None if value.is_null() => {}
                None => issues.push((name.clone(), MESSAGE_NOT_OBJECT.into())),
            }
        } else {
            flat.push((name.clone(), value));
        }
    }
    for (key, value) in flat {
        match FIELDS.iter().find(|(known, ..)| *known == key) {
            None => issues.push((key, MESSAGE_UNKNOWN_KEY.into())),
            Some((known, _, kind)) => match valid(*kind, value) {
                Ok(()) => updates.push((known, value.clone())),
                Err(message) => issues.push((key, message)),
            },
        }
    }
    if !issues.is_empty() {
        return Err(issues);
    }
    for (key, value) in updates {
        set(document, key, value);
    }
    tidy(document);
    Ok(())
}

fn real_env(name: &str) -> Option<String> {
    std::env::var(name).ok()
}

/// Answers `/api/settings/general`; `None` for any other route.
pub fn handle(method: &Method, path: &str, body: &Value) -> Option<(u16, Value)> {
    let segments: Vec<&str> = path
        .trim_start_matches("/api")
        .trim_matches('/')
        .split('/')
        .collect();
    if segments != [SETTINGS_SEGMENT, SEGMENT_GENERAL] {
        return None;
    }
    let outcome = match method {
        Method::Get => config_file()
            .map_or_else(|| Ok(json!({})), |file| load_document(&file))
            .map(|document| (200, view(&document, &real_env))),
        Method::Put => require_config_file().and_then(|file| replace(&file, body, &real_env)),
        _ => return None,
    };
    Some(outcome.unwrap_or_else(ProviderSettingsFailure::into_reply))
}

fn replace(
    file: &Path,
    body: &Value,
    env: &dyn Fn(&str) -> Option<String>,
) -> Result<(u16, Value), ProviderSettingsFailure> {
    let _guard = WRITE_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let before = load_document(file)?;
    let mut after = before.clone();
    if let Err(issues) = merge(&mut after, body) {
        return Ok(invalid(issues));
    }
    if after != before {
        write_document(file, &after)?;
    }
    let mut reply = view(&after, env);
    let reload = RESTART_KEYS
        .iter()
        .any(|key| get(&before, key) != get(&after, key));
    reply["reloadRequired"] = json!(reload);
    Ok((200, reply))
}

/// The user config as a JSON object; empty when absent or unreadable.
pub fn stored() -> Value {
    config_file()
        .and_then(|file| load_document(&file).ok())
        .unwrap_or_else(|| json!({}))
}

fn strings(document: &Value, key: &str) -> Vec<String> {
    get(document, key)
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|i| i.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

/// `daemon.allowed_roots` as one `;`/`:`-joined value, shaped like `AIDP_ALLOWED_ROOTS`.
pub fn allowed_roots_joined(document: &Value) -> Option<std::ffi::OsString> {
    let roots = strings(document, KEY_ALLOWED_ROOTS);
    (!roots.is_empty())
        .then(|| std::env::join_paths(roots).ok())
        .flatten()
}

pub fn allowed_origins(document: &Value) -> Vec<String> {
    strings(document, KEY_ALLOWED_ORIGINS)
}

pub fn max_chain_depth(document: &Value) -> Option<u32> {
    get(document, KEY_MAX_CHAIN_DEPTH)
        .and_then(Value::as_u64)
        .filter(|n| (CHAIN_DEPTH_RANGE.0..=CHAIN_DEPTH_RANGE.1).contains(n))
        .map(|n| n as u32)
}

pub fn automation_max_utilization(document: &Value) -> Option<f64> {
    get(document, KEY_AUTOMATION_MAX_UTILIZATION)
        .and_then(Value::as_f64)
        .filter(|n| (UTILIZATION_RANGE.0..=UTILIZATION_RANGE.1).contains(n))
}

pub fn auto_close(document: &Value) -> Option<bool> {
    get(document, KEY_AUTO_CLOSE).and_then(Value::as_bool)
}

pub fn max_parallel(document: &Value) -> Option<usize> {
    get(document, KEY_MAX_PARALLEL)
        .and_then(Value::as_u64)
        .filter(|n| (MAX_PARALLEL_RANGE.0..=MAX_PARALLEL_RANGE.1).contains(n))
        .map(|n| n as usize)
}

#[cfg(test)]
#[path = "tests/units/general_settings_tests.rs"]
mod tests;
