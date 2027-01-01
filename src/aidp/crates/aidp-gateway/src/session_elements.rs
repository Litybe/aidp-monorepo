//! The files, images, links and attachments a session touched, gathered from its recorded events.

use crate::models::constants::session_elements::*;
use crate::session_images::{extract_image_refs, image_mime};
use aidp_agents::models::enums::session_event_kind::SessionEventKind;
use aidp_api_types::{SessionElement, SessionElementKind};
use serde_json::Value;
use std::collections::HashMap;
use std::path::Path;
use std::time::UNIX_EPOCH;

fn file_name(target: &str) -> String {
    target
        .trim_end_matches(['/', '\\'])
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(target)
        .to_string()
}

fn host_of(url: &str) -> String {
    let rest = URL_SCHEMES
        .iter()
        .find_map(|scheme| url.strip_prefix(scheme))
        .unwrap_or(url);
    rest.split(['/', '?', '#'])
        .next()
        .unwrap_or(rest)
        .to_string()
}

fn kind_of_path(target: &str) -> SessionElementKind {
    match target.rsplit_once('.').and_then(|(_, ext)| image_mime(ext)) {
        Some(_) => SessionElementKind::Image,
        None => SessionElementKind::File,
    }
}

fn absolute(path: &str, cwd: &str) -> String {
    if Path::new(path).is_absolute() || path.starts_with('/') || cwd.is_empty() {
        path.to_string()
    } else {
        format!("{}/{}", cwd.trim_end_matches(['/', '\\']), path)
    }
}

/// The `http(s)` links of a text, without the punctuation that closes them.
pub fn urls_of(text: &str) -> Vec<String> {
    text.split_whitespace()
        .filter_map(|word| {
            let word = word
                .rsplit_once(MARKDOWN_LINK_OPEN)
                .map_or(word, |(_, tail)| tail);
            let start = URL_SCHEMES
                .iter()
                .filter_map(|scheme| word.find(scheme))
                .min()?;
            let url = word[start..].trim_end_matches(URL_TRAILING);
            let scheme_len = URL_SCHEMES
                .iter()
                .find(|scheme| url.starts_with(*scheme))
                .map_or(0, |scheme| scheme.len());
            (url.len() > scheme_len).then(|| url.to_string())
        })
        .collect()
}

fn element(kind: SessionElementKind, target: String, at: Option<u64>) -> SessionElement {
    let name = match kind {
        SessionElementKind::Web => host_of(&target),
        _ => file_name(&target),
    };
    SessionElement {
        kind,
        target,
        name,
        at,
    }
}

fn tool_targets(event: &Value, cwd: &str) -> Vec<(SessionElementKind, String)> {
    let tool = event
        .get(EVENT_NAME_KEY)
        .and_then(Value::as_str)
        .unwrap_or_default();
    let Some(input) = event.get(EVENT_INPUT_KEY).filter(|input| input.is_object()) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    if !DIRECTORY_TOOLS.contains(&tool) {
        for key in PATH_KEYS {
            if let Some(path) = input
                .get(*key)
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|path| !path.is_empty())
            {
                let full = absolute(path, cwd);
                found.push((kind_of_path(&full), full));
            }
        }
    }
    if let Some(url) = input.get(URL_KEY).and_then(Value::as_str) {
        if !urls_of(url).is_empty() {
            found.push((SessionElementKind::Web, url.trim().to_string()));
        }
    }
    found
}

/// The attachment files in `dir` (a session's `<id>.uploads/`), newest first, with their mtime.
pub fn attachments_in(dir: &Path) -> Vec<SessionElement> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        .map(|entry| {
            let modified = entry
                .metadata()
                .and_then(|meta| meta.modified())
                .ok()
                .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                .and_then(|elapsed| u64::try_from(elapsed.as_millis()).ok());
            element(
                SessionElementKind::Attachment,
                entry.path().to_string_lossy().into_owned(),
                modified,
            )
        })
        .collect()
}

/// One deduplicated list, newest touch first: tool paths and urls, images, links and image paths
/// cited in the agent's texts, then `attachments`. Relative tool paths resolve against `cwd`.
pub fn elements_from_events(
    events: &[Value],
    cwd: &str,
    attachments: Vec<SessionElement>,
) -> Vec<SessionElement> {
    let mut known: HashMap<String, SessionElement> = HashMap::new();
    let mut keep = |found: SessionElement| {
        let entry = known
            .entry(found.target.clone())
            .or_insert_with(|| found.clone());
        if found.at > entry.at {
            entry.at = found.at;
        }
        if found.kind == SessionElementKind::Attachment {
            entry.kind = SessionElementKind::Attachment;
        }
    };
    for event in events {
        let at = event.get(EVENT_TIME_KEY).and_then(Value::as_u64);
        let text = event
            .get(EVENT_TEXT_KEY)
            .and_then(Value::as_str)
            .unwrap_or_default();
        let kind = event
            .get(EVENT_KIND_KEY)
            .and_then(Value::as_str)
            .unwrap_or_default();
        if kind == KIND_IMAGE_EVENT {
            if let Some(path) = event.get(EVENT_PATH_KEY).and_then(Value::as_str) {
                keep(element(SessionElementKind::Image, path.to_string(), at));
            }
        } else if kind == SessionEventKind::ToolUse.as_str() {
            for (kind, target) in tool_targets(event, cwd) {
                keep(element(kind, target, at));
            }
        } else if kind == SessionEventKind::Text.as_str() {
            for url in urls_of(text) {
                keep(element(SessionElementKind::Web, url, at));
            }
            for path in extract_image_refs(text) {
                keep(element(SessionElementKind::Image, path, at));
            }
        }
    }
    for attachment in attachments {
        keep(attachment);
    }
    let mut all: Vec<SessionElement> = known.into_values().collect();
    all.sort_by(|left, right| {
        right
            .at
            .cmp(&left.at)
            .then_with(|| left.target.cmp(&right.target))
    });
    all.truncate(MAX_ELEMENTS);
    all
}

#[cfg(test)]
#[path = "../tests/unit/session_elements_tests.rs"]
mod tests;
