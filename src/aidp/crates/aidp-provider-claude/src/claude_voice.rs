//! Claude Code voice dictation: `voice` in `~/.claude/settings.json` and a `voice:pushToTalk` key in
//! `~/.claude/keybindings.json` (`{ "bindings": [ { "context": "Chat", "bindings": { key: action } } ] }`).

use std::path::{Path, PathBuf};

use aidp_agents::{AgentError, VoiceSetupReport};
use serde_json::{json, Value};

/// The key the client presses in the CLI.
pub(crate) const VOICE_KEY: &str = "F5";
const BINDING_KEY: &str = "f5";
const ACTION: &str = "voice:pushToTalk";
const CONTEXT: &str = "Chat";
const LANGUAGE: &str = "fr";
const SETTINGS_FILE: &str = ".claude/settings.json";
const KEYBINDINGS_FILE: &str = ".claude/keybindings.json";
const BACKUP_SUFFIX: &str = ".bak";

fn config_error(message: String) -> AgentError {
    AgentError::Config(message)
}

fn read(path: &Path, absent: Value) -> Result<Value, AgentError> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(absent),
        Err(error) => return Err(config_error(format!("{}: {error}", path.display()))),
    };
    match serde_json::from_str::<Value>(&text) {
        Ok(value) if value.is_object() => Ok(value),
        _ => Err(config_error(format!(
            "{} is not a JSON object, left untouched",
            path.display()
        ))),
    }
}

fn default_keybindings() -> Value {
    json!({
        "$schema": "https://www.schemastore.org/claude-code-keybindings.json",
        "$docs": "https://code.claude.com/docs/en/keybindings",
        "bindings": []
    })
}

/// The `bindings` maps of the blocks of `context`.
fn blocks<'a>(doc: &'a Value, context: &'a str) -> impl Iterator<Item = &'a serde_json::Map<String, Value>> {
    doc.get("bindings")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(move |block| block.get("context").and_then(Value::as_str) == Some(context))
        .filter_map(|block| block.get("bindings").and_then(Value::as_object))
}

fn f5_bound(keys: &Value) -> bool {
    blocks(keys, CONTEXT).any(|map| map.get(BINDING_KEY).and_then(Value::as_str) == Some(ACTION))
}

/// True when dictation is enabled and F5 toggles it.
pub(crate) fn is_ready(home: &Path) -> bool {
    let settings = read(&home.join(SETTINGS_FILE), json!({}));
    let keys = read(&home.join(KEYBINDINGS_FILE), json!({}));
    matches!((settings, keys), (Ok(s), Ok(k))
        if s.pointer("/voice/enabled") == Some(&Value::Bool(true)) && f5_bound(&k))
}

/// Adds `f5 -> voice:pushToTalk` to the Chat context; a conflict with a binding of the user is an error.
fn bind(keys: &mut Value) -> Result<(), AgentError> {
    if f5_bound(keys) {
        return Ok(());
    }
    let all = keys.get("bindings").and_then(Value::as_array);
    for block in all.into_iter().flatten() {
        let context = block.get("context").and_then(Value::as_str).unwrap_or("");
        let map = block.get("bindings").and_then(Value::as_object);
        for (key, action) in map.into_iter().flatten() {
            if action.as_str() == Some(ACTION) {
                return Err(config_error(format!(
                    "{ACTION} is already bound to `{key}` ({context}) in {KEYBINDINGS_FILE}"
                )));
            }
        }
    }
    if blocks(keys, CONTEXT).any(|map| map.contains_key(BINDING_KEY)) {
        return Err(config_error(format!(
            "`{BINDING_KEY}` is already bound to another action in {KEYBINDINGS_FILE}"
        )));
    }
    let list = keys
        .as_object_mut()
        .and_then(|object| object.entry("bindings").or_insert_with(|| json!([])).as_array_mut())
        .ok_or_else(|| config_error(format!("`bindings` of {KEYBINDINGS_FILE} is not an array")))?;
    let existing = list.iter_mut().find_map(|block| {
        if block.get("context").and_then(Value::as_str) != Some(CONTEXT) {
            return None;
        }
        block.get_mut("bindings").and_then(Value::as_object_mut)
    });
    match existing {
        Some(map) => {
            map.insert(BINDING_KEY.to_string(), json!(ACTION));
        }
        None => list.push(json!({ "context": CONTEXT, "bindings": { BINDING_KEY: ACTION } })),
    }
    Ok(())
}

/// Turns dictation on in the settings; the language is added only when none is set.
fn enable(settings: &mut Value) -> Result<(), AgentError> {
    let object = settings.as_object_mut().expect("read returns an object");
    let voice = object.entry("voice").or_insert_with(|| json!({}));
    let voice = voice
        .as_object_mut()
        .ok_or_else(|| config_error(format!("`voice` of {SETTINGS_FILE} is not an object")))?;
    voice.insert("enabled".to_string(), json!(true));
    voice.entry("mode").or_insert_with(|| json!("tap"));
    object
        .entry("language")
        .or_insert_with(|| json!(LANGUAGE));
    Ok(())
}

fn write(path: &Path, doc: &Value) -> Result<(), AgentError> {
    let fail = |error: std::io::Error| config_error(format!("{}: {error}", path.display()));
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(fail)?;
    }
    let backup = PathBuf::from(format!("{}{BACKUP_SUFFIX}", path.display()));
    if path.is_file() && !backup.exists() {
        std::fs::copy(path, &backup).map_err(fail)?;
    }
    let text = serde_json::to_string_pretty(doc).map_err(|error| config_error(error.to_string()))?;
    std::fs::write(path, format!("{text}\n")).map_err(fail)
}

/// Writes what voice dictation needs under `home`; nothing is written when either file cannot be changed safely.
pub(crate) fn setup(home: &Path) -> Result<VoiceSetupReport, AgentError> {
    let settings_path = home.join(SETTINGS_FILE);
    let keys_path = home.join(KEYBINDINGS_FILE);
    let settings_before = read(&settings_path, json!({}))?;
    let keys_before = read(&keys_path, default_keybindings())?;
    let (mut settings, mut keys) = (settings_before.clone(), keys_before.clone());
    bind(&mut keys)?;
    enable(&mut settings)?;
    let mut changed = Vec::new();
    for (path, doc, before) in [
        (settings_path, settings, settings_before),
        (keys_path, keys, keys_before),
    ] {
        if doc != before {
            write(&path, &doc)?;
            changed.push(path.display().to_string());
        }
    }
    Ok(VoiceSetupReport {
        restart_required: !changed.is_empty(),
        changed,
    })
}

#[cfg(test)]
#[path = "../tests/unit/claude_voice_tests.rs"]
mod tests;
