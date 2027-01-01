//! Files a session route serves: images, audio and video inline, any safe file as a download.

use crate::models::constants::session_media::*;
use crate::models::static_file::StaticFile;
use crate::session_text_files::is_denied_name;
use aidp_gateway_base::models::constants::static_ui::{CACHE_REVALIDATE, MIME_DEFAULT};
use aidp_gateway_sessions::session_images::{guard_path, image_mime, Refusal, MAX_IMAGE_BYTES};
use std::path::{Path, PathBuf};

/// The byte span a `Range` header asks for, inclusive on both ends.
#[derive(Debug, PartialEq, Eq)]
pub enum RangeSpan {
    Satisfiable(u64, u64),
    Unsatisfiable,
}

/// The content type of an audio or video extension; `None` for anything else.
pub fn media_mime(extension: &str) -> Option<&'static str> {
    let lower = extension.to_ascii_lowercase();
    MEDIA_TYPES
        .iter()
        .find(|(known, _)| *known == lower)
        .map(|(_, mime)| *mime)
}

fn extension_of(name: &str) -> &str {
    Path::new(name)
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or_default()
}

fn inline_mime(name: &str) -> Option<&'static str> {
    let ext = extension_of(name);
    image_mime(ext).or_else(|| media_mime(ext))
}

fn is_inline_name(name: &str) -> bool {
    inline_mime(name).is_some()
}

fn is_downloadable_name(name: &str) -> bool {
    !is_denied_name(name)
}

/// A header-safe attachment disposition for the file name of `path`.
pub fn attachment_disposition(path: &Path) -> String {
    let name: String = path
        .file_name()
        .map(|file| file.to_string_lossy().into_owned())
        .unwrap_or_default()
        .chars()
        .map(|c| {
            if c.is_ascii_graphic() && !matches!(c, '"' | '\\') || c == ' ' {
                c
            } else {
                REPLACEMENT_CHAR
            }
        })
        .collect();
    let name = if name.is_empty() {
        FALLBACK_FILE_NAME
    } else {
        &name
    };
    format!("attachment; filename=\"{name}\"")
}

/// Reads the guarded file `raw`: an image, audio or video inline, or with `download` any file
/// that is not a secret or repository internal.
pub fn read_session_file(
    raw: &str,
    roots: &[PathBuf],
    download: bool,
) -> Result<StaticFile, Refusal> {
    let (accepts, reason): (fn(&str) -> bool, &'static str) = if download {
        (is_downloadable_name, "file is not downloadable")
    } else {
        (is_inline_name, "not an image, audio or video file")
    };
    let path = guard_path(raw, roots, accepts, reason)?;
    let name = path.to_string_lossy();
    let content_type = inline_mime(&name).unwrap_or(MIME_DEFAULT);
    let limit = if image_mime(extension_of(&name)).is_some() {
        MAX_IMAGE_BYTES
    } else {
        MAX_MEDIA_BYTES
    };
    let meta = std::fs::metadata(&path).map_err(|_| Refusal::NotFound)?;
    if meta.len() > limit {
        return Err(Refusal::TooLarge);
    }
    let bytes = std::fs::read(&path).map_err(|_| Refusal::NotFound)?;
    Ok(StaticFile {
        bytes,
        content_type,
        cache_control: CACHE_REVALIDATE,
        content_encoding: None,
        content_disposition: download.then(|| attachment_disposition(&path)),
        content_security_policy: None,
    })
}

/// The span of a single `bytes=a-b`, `bytes=a-` or `bytes=-n` header over `total` bytes;
/// `None` when the header is absent or not a single byte range.
pub fn parse_range(header: &str, total: u64) -> Option<RangeSpan> {
    let spec = header.trim().strip_prefix(RANGE_UNIT_PREFIX)?;
    let (from, to) = spec.split_once('-')?;
    let (from, to) = (from.trim(), to.trim());
    if from.is_empty() {
        let suffix: u64 = to.parse().ok()?;
        return Some(if suffix == 0 || total == 0 {
            RangeSpan::Unsatisfiable
        } else {
            RangeSpan::Satisfiable(total.saturating_sub(suffix), total - 1)
        });
    }
    let start: u64 = from.parse().ok()?;
    let end = if to.is_empty() {
        u64::MAX
    } else {
        to.parse().ok()?
    };
    if start >= total || end < start {
        return Some(RangeSpan::Unsatisfiable);
    }
    Some(RangeSpan::Satisfiable(start, end.min(total - 1)))
}

#[cfg(test)]
#[path = "../tests/unit/session_media_tests.rs"]
mod tests;
