//! Images shown inline in a session chat: inline MCP image blocks written to disk, local image
//! paths cited in a text, and the confined route that serves them.

use crate::models::constants::static_ui::CACHE_REVALIDATE;
use crate::models::static_file::StaticFile;
use base64::Engine;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};

/// Largest image the route serves, in bytes.
pub const MAX_IMAGE_BYTES: u64 = 20 * 1024 * 1024;
/// Most images one text can raise.
const MAX_REFS: usize = 8;
const PLACEHOLDER: &str = "[image]";
const NOT_AN_IMAGE: &str = "not an image file";

/// An image the provider sent inline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InlineImage {
    pub media_type: String,
    pub data_base64: String,
}

impl From<&aidp_agents::AgentImage> for InlineImage {
    fn from(image: &aidp_agents::AgentImage) -> Self {
        Self {
            media_type: image.media_type.clone(),
            data_base64: image.data_base64.clone(),
        }
    }
}

/// The content type of an image extension; `None` when it is not a served image type.
pub fn image_mime(extension: &str) -> Option<&'static str> {
    match extension.to_ascii_lowercase().as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "gif" => Some("image/gif"),
        "webp" => Some("image/webp"),
        _ => None,
    }
}

fn extension_of(media_type: &str) -> Option<&'static str> {
    match media_type {
        "image/png" => Some("png"),
        "image/jpeg" | "image/jpg" => Some("jpg"),
        "image/gif" => Some("gif"),
        "image/webp" => Some("webp"),
        _ => None,
    }
}

fn path_mime(path: &str) -> Option<&'static str> {
    path.rsplit_once('.').and_then(|(_, ext)| image_mime(ext))
}

/// The image block of a tool output, in MCP (`data`+`mimeType`) or Claude (`source.data`) shape.
fn inline_of(block: &Value) -> Option<InlineImage> {
    if block["type"] != "image" {
        return None;
    }
    let source = block.get("source").unwrap_or(block);
    let data = source["data"].as_str()?;
    let media = source["media_type"]
        .as_str()
        .or_else(|| source["mimeType"].as_str())?;
    Some(InlineImage {
        media_type: media.to_string(),
        data_base64: data.to_string(),
    })
}

/// A tool output without its image blocks (each replaced by a text `[image]`) and those images.
pub fn split_images(output: &Value) -> (Value, Vec<InlineImage>) {
    let Some(blocks) = output.as_array() else {
        return (output.clone(), Vec::new());
    };
    let mut images = Vec::new();
    let kept = blocks
        .iter()
        .map(|block| match inline_of(block) {
            Some(image) => {
                images.push(image);
                json!({"type": "text", "text": PLACEHOLDER})
            }
            None => block.clone(),
        })
        .collect();
    (Value::Array(kept), images)
}

/// Writes `image` under `dir` as `<sha256>.<ext>` (same bytes, same file); `None` on a bad
/// payload, an unknown type or an oversized image.
pub fn save_inline(dir: &Path, image: &InlineImage) -> Option<PathBuf> {
    let ext = extension_of(&image.media_type)?;
    if image.data_base64.len() as u64 > MAX_IMAGE_BYTES / 3 * 4 + 4 {
        return None;
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(image.data_base64.trim())
        .ok()?;
    if bytes.is_empty() || bytes.len() as u64 > MAX_IMAGE_BYTES {
        return None;
    }
    let name = format!("{:x}.{ext}", Sha256::digest(&bytes));
    std::fs::create_dir_all(dir).ok()?;
    let path = dir.join(name);
    if !path.exists() {
        std::fs::write(&path, &bytes).ok()?;
    }
    Some(path)
}

fn clean_candidate(raw: &str) -> &str {
    raw.trim_matches(|c: char| matches!(c, '"' | '\'' | '`' | '(' | ')' | '<' | '>' | ',' | ';'))
}

fn is_absolute_path(candidate: &str) -> bool {
    let bytes = candidate.as_bytes();
    let drive = bytes.len() > 2
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && matches!(bytes[2], b'\\' | b'/');
    drive || candidate.starts_with('/')
}

fn push_ref(out: &mut Vec<String>, raw: &str) {
    let candidate = clean_candidate(raw);
    if is_absolute_path(candidate)
        && path_mime(candidate).is_some()
        && !out.iter().any(|known| known == candidate)
        && out.len() < MAX_REFS
    {
        out.push(candidate.to_string());
    }
}

/// Absolute local image paths a text cites: bare paths, `![alt](path)` and `MEDIA:path`.
/// Relative paths, URLs and other extensions are ignored.
pub fn extract_image_refs(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    // Paths may hold spaces only inside markdown parentheses or after `MEDIA:`.
    for line in text.lines() {
        if let Some(rest) = line.trim().strip_prefix("MEDIA:") {
            push_ref(&mut out, rest.trim());
        }
        let mut rest = line;
        while let Some(start) = rest.find("](") {
            let after = &rest[start + 2..];
            let Some(end) = after.find(')') else { break };
            push_ref(&mut out, &after[..end]);
            rest = &after[end..];
        }
        for word in line.split_whitespace() {
            let word = word.strip_prefix("MEDIA:").unwrap_or(word);
            let word = word.rsplit_once("](").map_or(word, |(_, tail)| tail);
            if !word.contains("://") {
                push_ref(&mut out, word);
            }
        }
    }
    out
}

/// Why the image route refuses a path.
#[derive(Debug, PartialEq, Eq)]
pub enum Refusal {
    BadRequest(&'static str),
    Forbidden(&'static str),
    NotFound,
    TooLarge,
    Unsupported(&'static str),
}

/// The canonical image file `raw` names, when it is absolute, free of `..`, an image extension,
/// an existing regular file and under one of `roots`.
pub fn guard_image_path(raw: &str, roots: &[PathBuf]) -> Result<PathBuf, Refusal> {
    guard_path(raw, roots, |name| path_mime(name).is_some(), NOT_AN_IMAGE)
}

/// The canonical file `raw` names, when it is absolute, free of `..`, accepted by `accepts`
/// (before and after symlink resolution), an existing regular file and under one of `roots`.
pub fn guard_path(
    raw: &str,
    roots: &[PathBuf],
    accepts: fn(&str) -> bool,
    refusal_reason: &'static str,
) -> Result<PathBuf, Refusal> {
    let path = Path::new(raw);
    if !path.is_absolute() {
        return Err(Refusal::BadRequest("path must be absolute"));
    }
    if path.components().any(|part| part == Component::ParentDir) {
        return Err(Refusal::Forbidden("path must not contain `..`"));
    }
    if !accepts(raw) {
        return Err(Refusal::Forbidden(refusal_reason));
    }
    let resolved = std::fs::canonicalize(path)
        .ok()
        .filter(|found| found.is_file())
        .ok_or(Refusal::NotFound)?;
    let plain = aidp_state::plain_path(&resolved);
    let inside = roots
        .iter()
        .filter_map(|root| std::fs::canonicalize(root).ok())
        .any(|root| {
            crate::workspace_resolver::is_inside_root(
                &plain.to_string_lossy(),
                &root.to_string_lossy(),
            )
        });
    if !inside {
        return Err(Refusal::Forbidden("path is outside the allowed roots"));
    }
    if !accepts(&plain.to_string_lossy()) {
        return Err(Refusal::Forbidden(refusal_reason));
    }
    Ok(plain)
}

/// Reads the guarded image `raw` for the route.
pub fn read_image(raw: &str, roots: &[PathBuf]) -> Result<StaticFile, Refusal> {
    let path = guard_image_path(raw, roots)?;
    let meta = std::fs::metadata(&path).map_err(|_| Refusal::NotFound)?;
    if meta.len() > MAX_IMAGE_BYTES {
        return Err(Refusal::TooLarge);
    }
    let content_type = path_mime(&path.to_string_lossy()).ok_or(Refusal::NotFound)?;
    let bytes = std::fs::read(&path).map_err(|_| Refusal::NotFound)?;
    Ok(StaticFile {
        bytes,
        content_type,
        cache_control: CACHE_REVALIDATE,
        content_encoding: None,
        content_disposition: None,
        content_security_policy: None,
    })
}

/// The roots a session may show images from: `allowed`, its images folder, and its `cwd` only
/// when that lies under an allowed root.
pub fn image_roots(allowed: &[PathBuf], images_dir: PathBuf, cwd: &str) -> Vec<PathBuf> {
    let mut roots = allowed.to_vec();
    roots.push(images_dir);
    let under_allowed = allowed
        .iter()
        .any(|root| crate::workspace_resolver::is_inside_root(cwd, &root.to_string_lossy()));
    if under_allowed {
        roots.push(PathBuf::from(cwd));
    }
    roots
}

/// Session events (`kind: image`) for the images of one tool output or text: inline ones are
/// saved under `images_dir`, cited paths kept when they pass the guard of `roots`. A path
/// already in `seen` is skipped; the new ones are added to it.
pub fn image_events(
    images_dir: &Path,
    tool_use_id: Option<&str>,
    inline: &[InlineImage],
    text: &str,
    roots: &[PathBuf],
    seen: &mut HashSet<String>,
) -> Vec<Value> {
    let saved = inline
        .iter()
        .filter_map(|image| save_inline(images_dir, image));
    let cited = extract_image_refs(text)
        .into_iter()
        .filter_map(|raw| guard_image_path(&raw, roots).ok());
    saved
        .chain(cited)
        .filter_map(|path| {
            let name = path.to_string_lossy().into_owned();
            if !seen.insert(name.clone()) {
                return None;
            }
            Some(json!({
                "kind": "image",
                "toolUseId": tool_use_id,
                "mediaType": path_mime(&name)?,
                "path": name,
            }))
        })
        .collect()
}

#[cfg(test)]
#[path = "tests/units/session_images_tests.rs"]
mod tests;
