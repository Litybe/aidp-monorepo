use super::{ProjectIndex, BUILTIN_GUIDS};
use crate::assets::resolve_asset;
use crate::error::UnityError;
use regex::Regex;
use serde_yaml::Value;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

pub(super) const CLASS_GAME_OBJECT: u32 = 1;
pub(super) const CLASS_ANIMATION_CLIP: u32 = 74;
pub(super) const CLASS_ANIMATOR_CONTROLLER: u32 = 91;
pub(super) const CLASS_MONO_BEHAVIOUR: u32 = 114;
pub(super) const CLASS_SPRITE_RENDERER: u32 = 212;
pub(super) const CLASS_PREFAB_INSTANCE: u32 = 1001;
/// Serialization bookkeeping of every Unity object, never shown as a field.
pub(super) const INTERNAL_FIELDS: [&str; 8] = [
    "m_ObjectHideFlags",
    "m_CorrespondingSourceObject",
    "m_PrefabInstance",
    "m_PrefabAsset",
    "m_GameObject",
    "m_Script",
    "m_EditorHideFlags",
    "m_EditorClassIdentifier",
];
const MAX_YAML_BYTES: u64 = 64 * 1024 * 1024;

pub(super) static HEADER_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)^--- !u!(\d+) &(-?\d+)( stripped)?[ \t]*\r?$")
        .unwrap_or_else(|_| unreachable!("static pattern"))
});
pub(super) static GUID_QUOTE_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"guid: ([0-9a-f]{32})").unwrap_or_else(|_| unreachable!("static pattern"))
});

pub(super) struct Doc<'a> {
    pub class: u32,
    pub file_id: String,
    pub stripped: bool,
    pub body: &'a str,
}

/// A parsed document: `type_name` is the top-level key, `value` its mapping.
pub(super) struct Parsed {
    pub class: u32,
    pub file_id: String,
    pub stripped: bool,
    pub type_name: String,
    pub value: Value,
}

pub(super) fn invalid(name: &'static str, value: impl Into<String>) -> UnityError {
    UnityError::InvalidValue {
        name,
        value: value.into(),
    }
}

pub(super) fn split_docs(text: &str) -> Vec<Doc<'_>> {
    let headers: Vec<_> = HEADER_RE.captures_iter(text).collect();
    headers
        .iter()
        .enumerate()
        .filter_map(|(i, caps)| {
            let whole = caps.get(0)?;
            let end = headers
                .get(i + 1)
                .and_then(|next| next.get(0))
                .map_or(text.len(), |m| m.start());
            Some(Doc {
                class: caps[1].parse().ok()?,
                file_id: caps[2].to_string(),
                stripped: caps.get(3).is_some(),
                body: &text[whole.end()..end],
            })
        })
        .collect()
}

pub(super) fn parse_doc(doc: &Doc<'_>) -> Option<Parsed> {
    let quoted = GUID_QUOTE_RE.replace_all(doc.body, r#"guid: "$1""#);
    let root: Value = serde_yaml::from_str(&quoted).ok()?;
    let (key, value) = root.as_mapping()?.iter().next()?;
    Some(Parsed {
        class: doc.class,
        file_id: doc.file_id.clone(),
        stripped: doc.stripped,
        type_name: key.as_str()?.to_string(),
        value: value.clone(),
    })
}

pub(super) fn parse_yaml(text: &str) -> Value {
    let quoted = GUID_QUOTE_RE.replace_all(text, r#"guid: "$1""#);
    serde_yaml::from_str(&quoted).unwrap_or(Value::Null)
}

pub(super) fn id_of(value: &Value) -> Option<String> {
    match value {
        Value::Number(n) => n
            .as_i64()
            .map(|v| v.to_string())
            .or_else(|| n.as_u64().map(|v| v.to_string())),
        Value::String(s) => Some(s.clone()),
        _ => None,
    }
}

pub(super) fn file_id(value: &Value, key: &str) -> Option<String> {
    id_of(value.get(key)?.get("fileID")?)
}

pub(super) fn guid_of(value: &Value) -> Option<String> {
    value.get("guid")?.as_str().map(str::to_string)
}

pub(super) fn text_of(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}

pub(super) fn vec3(value: Option<&Value>, default: [f32; 3]) -> [f32; 3] {
    let Some(v) = value else {
        return default;
    };
    let axis = |k: &str, d: f32| v.get(k).and_then(Value::as_f64).map_or(d, |n| n as f32);
    [
        axis("x", default[0]),
        axis("y", default[1]),
        axis("z", default[2]),
    ]
}

pub(super) fn flag(value: Option<&Value>, default: bool) -> bool {
    match value {
        Some(Value::Bool(b)) => *b,
        Some(v) => v.as_i64().map_or(default, |n| n != 0),
        None => default,
    }
}

/// True when the script `guid` of a `MonoBehaviour` names no asset of the project, of the engine or of
/// its packages.
pub(super) fn script_is_missing(guid: &str, index: &ProjectIndex) -> bool {
    index.find_guid(guid).is_none()
        && !BUILTIN_GUIDS.contains(&guid)
        && !index.external.contains(guid)
}

/// The regular file `rel` names under `project`, confined to `Assets/` and to the extension `ext`.
pub(super) fn safe_asset(project: &Path, rel: &str, ext: &str) -> Result<PathBuf, UnityError> {
    let bad = || invalid("path", rel);
    let resolved = resolve_asset(project, rel)
        .filter(|_| rel.ends_with(ext))
        .ok_or_else(bad)?;
    let size = std::fs::metadata(&resolved).map_err(|_| bad())?.len();
    if size > MAX_YAML_BYTES {
        return Err(bad());
    }
    Ok(resolved)
}

pub(super) fn read_yaml_asset(project: &Path, rel: &str, ext: &str) -> Result<String, UnityError> {
    let file = safe_asset(project, rel, ext)?;
    let bytes = std::fs::read(file)?;
    String::from_utf8(bytes).map_err(|_| invalid("path", format!("{rel} is not UTF-8")))
}
