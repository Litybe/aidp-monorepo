use super::prefabs::PREFAB_EXT;
use super::units::{invalid, safe_asset};
use crate::UnityError;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::LazyLock;

const CLASS_PREFAB_INSTANCE: &str = "1001";
const NO_QUOTE_START: &str = "-?:,[]{}#&*!|>'\"%@`";
const WORDS: [&str; 8] = ["true", "false", "null", "yes", "no", "on", "off", "~"];

static HEADER_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^--- !u!(\d+) &(-?\d+)").unwrap_or_else(|_| unreachable!("static pattern"))
});
static NUMBER_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^-?\d+(\.\d+)?([eE][+-]?\d+)?$").unwrap_or_else(|_| unreachable!("static pattern"))
});
static TARGET_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\s*- target: \{fileID: (-?\d+)")
        .unwrap_or_else(|_| unreachable!("static pattern"))
});

/// One field edit: `file_id` names a `--- !u!<class> &<file_id>` block, `property_path` a top-level
/// key (`m_Name`), a vector axis (`m_LocalPosition.x`) or, on a `PrefabInstance`, an override path.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PrefabFieldPatch {
    pub file_id: String,
    pub property_path: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PrefabPatchResult {
    pub path: String,
    pub dry_run: bool,
    pub applied: usize,
    pub diff: String,
}

struct Block {
    class: String,
    id: String,
    start: usize,
    end: usize,
}

fn blocks(lines: &[String]) -> Vec<Block> {
    let mut found: Vec<Block> = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        if let Some(caps) = HEADER_RE.captures(line) {
            if let Some(last) = found.last_mut() {
                last.end = i;
            }
            found.push(Block {
                class: caps[1].to_string(),
                id: caps[2].to_string(),
                start: i,
                end: lines.len(),
            });
        }
    }
    found
}

fn split_eol(line: &str) -> (&str, &str) {
    let content = line.trim_end_matches(['\r', '\n']);
    (content, &line[content.len()..])
}

fn needs_quotes(value: &str) -> bool {
    value.is_empty()
        || value != value.trim()
        || value.contains(": ")
        || value.contains(" #")
        || value.ends_with(':')
        || NUMBER_RE.is_match(value)
        || WORDS.contains(&value.to_ascii_lowercase().as_str())
        || value.starts_with(|c| NO_QUOTE_START.contains(c))
}

fn format_value(old: &str, new: &str) -> Result<String, UnityError> {
    let new = new.trim_matches(|c| c == '\r' || c == '\n');
    if new.contains(['\n', '\r', '\0']) {
        return Err(invalid("value", "control characters"));
    }
    if NUMBER_RE.is_match(old.trim()) {
        return match new.trim() {
            "true" => Ok("1".to_string()),
            "false" => Ok("0".to_string()),
            number if NUMBER_RE.is_match(number) => Ok(number.to_string()),
            _ => Err(invalid("value", format!("{new} is not a number"))),
        };
    }
    Ok(if needs_quotes(new) {
        format!("'{}'", new.replace('\'', "''"))
    } else {
        new.to_string()
    })
}

fn number(value: &str) -> Result<String, UnityError> {
    let value = value.trim();
    NUMBER_RE
        .is_match(value)
        .then(|| value.to_string())
        .ok_or_else(|| invalid("value", format!("{value} is not a number")))
}

fn patch_line(line: &str, key: &str, sub: Option<&str>, value: &str) -> Result<String, UnityError> {
    let (content, eol) = split_eol(line);
    let prefix = format!("  {key}:");
    let rest = &content[prefix.len()..];
    let updated = match sub {
        Some(axis) => {
            let pattern = Regex::new(&format!(r"([{{,]\s*{}: )([^,}}]+)", regex::escape(axis)))
                .map_err(|_| invalid("property_path", axis))?;
            if !pattern.is_match(rest) {
                return Err(invalid("property_path", format!("{key}.{axis}")));
            }
            let value = number(value)?;
            pattern
                .replace(rest, |c: &regex::Captures<'_>| format!("{}{value}", &c[1]))
                .into_owned()
        }
        None => {
            let old = rest.trim();
            if old.starts_with(['{', '[']) || old.is_empty() {
                return Err(invalid("property_path", format!("{key} is not a scalar")));
            }
            format!(" {}", format_value(old, value)?)
        }
    };
    Ok(format!("{prefix}{updated}{eol}"))
}

fn apply_field(
    lines: &mut [String],
    block: &Block,
    patch: &PrefabFieldPatch,
) -> Result<(), UnityError> {
    let (key, sub) = match patch.property_path.split_once('.') {
        Some((key, axis)) => (key, Some(axis)),
        None => (patch.property_path.as_str(), None),
    };
    let prefix = format!("  {key}:");
    let found = (block.start + 1..block.end).find(|&i| {
        lines[i]
            .strip_prefix(&prefix)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with([' ', '\r', '\n']))
    });
    let i = found.ok_or_else(|| invalid("property_path", &patch.property_path))?;
    lines[i] = patch_line(&lines[i], key, sub, &patch.value)?;
    Ok(())
}

fn apply_override(
    lines: &mut [String],
    blocks: &[Block],
    patch: &PrefabFieldPatch,
) -> Result<(), UnityError> {
    let (wanted_target, property) = match patch.property_path.split_once(':') {
        Some((target, property)) => (Some(target.to_string()), property),
        None => (None, patch.property_path.as_str()),
    };
    let by_id = blocks.iter().any(|b| b.id == patch.file_id);
    let mut target = String::new();
    for block in blocks.iter().filter(|b| b.class == CLASS_PREFAB_INSTANCE) {
        if by_id && block.id != patch.file_id {
            continue;
        }
        let mut matched = false;
        for line in &mut lines[block.start + 1..block.end] {
            if let Some(caps) = TARGET_RE.captures(line) {
                target = caps[1].to_string();
                matched = false;
            }
            let trimmed = line.trim().to_string();
            let wants = wanted_target
                .as_deref()
                .or_else(|| (!by_id).then_some(patch.file_id.as_str()));
            if trimmed.strip_prefix("propertyPath: ") == Some(property)
                && wants.is_none_or(|w| w == target)
            {
                matched = true;
            } else if matched && trimmed.starts_with("value:") {
                let (content, eol) = split_eol(line);
                let indent = &content[..content.len() - content.trim_start().len()];
                let old = trimmed["value:".len()..].trim();
                let value = format_value(old, &patch.value)?;
                *line = format!("{indent}value: {value}{eol}");
                return Ok(());
            }
        }
    }
    Err(invalid("property_path", &patch.property_path))
}

fn diff_of(path: &str, old: &[String], new: &[String], blocks: &[Block]) -> String {
    let mut out = format!("--- a/{path}\n+++ b/{path}\n");
    for (i, (before, after)) in old.iter().zip(new).enumerate() {
        if before == after {
            continue;
        }
        let block = blocks.iter().rev().find(|b| b.start <= i);
        let context = block.map_or(String::new(), |b| format!(" !u!{} &{}", b.class, b.id));
        out.push_str(&format!(
            "@@ -{n},1 +{n},1 @@{context}\n-{}\n+{}\n",
            split_eol(before).0,
            split_eol(after).0,
            n = i + 1
        ));
    }
    out
}

/// Applies `patches` to the prefab `rel_path` as line edits, so everything else stays byte for byte.
/// Writes through a temporary file unless `dry_run` or nothing changed.
pub fn patch_prefab(
    root: &Path,
    rel_path: &str,
    patches: &[PrefabFieldPatch],
    dry_run: bool,
) -> Result<PrefabPatchResult, UnityError> {
    patch_file(root, rel_path, PREFAB_EXT, patches, dry_run)
}

pub(super) fn patch_file(
    root: &Path,
    rel_path: &str,
    ext: &str,
    patches: &[PrefabFieldPatch],
    dry_run: bool,
) -> Result<PrefabPatchResult, UnityError> {
    let file = safe_asset(root, rel_path, ext)?;
    let text = String::from_utf8(std::fs::read(&file)?)
        .map_err(|_| invalid("path", format!("{rel_path} is not UTF-8")))?;
    let old: Vec<String> = text.split_inclusive('\n').map(str::to_string).collect();
    let mut lines = old.clone();
    let found = blocks(&lines);
    let mut applied = 0;
    for patch in patches {
        let before = lines.clone();
        match found
            .iter()
            .find(|b| b.id == patch.file_id && b.class != CLASS_PREFAB_INSTANCE)
        {
            Some(block) => apply_field(&mut lines, block, patch)?,
            None => apply_override(&mut lines, &found, patch)?,
        }
        applied += usize::from(before != lines);
    }
    let diff = diff_of(rel_path, &old, &lines, &found);
    if !dry_run && applied > 0 {
        let tmp = file.with_extension(format!("{}.aidp-tmp", ext.trim_start_matches('.')));
        std::fs::write(&tmp, lines.concat())?;
        std::fs::rename(&tmp, &file).inspect_err(|_| {
            let _ = std::fs::remove_file(&tmp);
        })?;
    }
    Ok(PrefabPatchResult {
        path: rel_path.to_string(),
        dry_run,
        applied,
        diff,
    })
}
