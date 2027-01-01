//! Tiny file store: atomic JSON documents and append-only JSONL logs.

use crate::models::enums::store_error::StoreError;
use serde::de::DeserializeOwned;
use serde::Serialize;
use std::fs;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

pub fn ensure_dir(dir: &Path) {
    let _ = fs::create_dir_all(dir);
}

/// The document at `file`, `fallback` when it does not exist or, with a warning, cannot be read.
pub fn read_json<T: DeserializeOwned>(file: &Path, fallback: T) -> T {
    match read_json_checked(file) {
        Ok(document) => document.unwrap_or(fallback),
        Err(error) => {
            tracing::warn!("{} cannot be read: {error}", file.display());
            fallback
        }
    }
}

/// A gateway JSON document that exists but cannot be read or parsed.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct UnreadableDocument {
    pub file: String,
    pub error: String,
}

/// The document at `file`: `Ok(None)` when it does not exist, `Err` when it exists but cannot be
/// read or parsed.
pub fn read_json_checked<T: DeserializeOwned>(file: &Path) -> Result<Option<T>, String> {
    if !file.exists() {
        return Ok(None);
    }
    let text = aidp_util::text::read_text_file(file).map_err(|error| error.to_string())?;
    serde_json::from_str(&text)
        .map(Some)
        .map_err(|error| error.to_string())
}

/// The list at `file` and the reason it was not loaded: a missing file is an empty list, an
/// unreadable one is an empty list that its owner must never save over.
pub fn load_list<T: DeserializeOwned>(file: &Path) -> (Vec<T>, Option<String>) {
    match read_json_checked::<Vec<T>>(file) {
        Ok(list) => (list.unwrap_or_default(), None),
        Err(error) => {
            tracing::error!(
                "{} cannot be read, it is left untouched: {error}",
                file.display()
            );
            (Vec::new(), Some(error))
        }
    }
}

/// The refusal of a write to `file` when its load failed with `load_error`.
pub fn ensure_writable(file: &Path, load_error: Option<&str>) -> anyhow::Result<()> {
    Ok(refuse_unreadable(file, load_error)?)
}

fn refuse_unreadable(file: &Path, load_error: Option<&str>) -> Result<(), StoreError> {
    match load_error {
        Some(reason) => Err(StoreError::Unreadable {
            path: file.to_path_buf(),
            reason: reason.to_string(),
        }),
        None => Ok(()),
    }
}

/// [`ensure_writable`] then [`write_json`], for an owner that answers a failed save.
pub fn save_document<T: Serialize + ?Sized>(
    file: &Path,
    load_error: Option<&str>,
    data: &T,
) -> Result<(), StoreError> {
    refuse_unreadable(file, load_error)?;
    let text = serde_json::to_string_pretty(data).map_err(|source| StoreError::Json {
        path: file.to_path_buf(),
        source,
    })?;
    if let Some(dir) = file.parent() {
        ensure_dir(dir);
    }
    aidp_util::fs::write_atomic(file, text.as_bytes()).map_err(|source| StoreError::Write {
        path: file.to_path_buf(),
        source,
    })
}

/// The unreadable-document report of `relative` under `state_dir` holding a `T`, when it is one.
pub fn document_error_of<T: DeserializeOwned>(
    state_dir: &Path,
    relative: &str,
) -> Option<UnreadableDocument> {
    read_json_checked::<T>(&state_dir.join(relative))
        .err()
        .map(|error| UnreadableDocument {
            file: relative.to_string(),
            error: format!("{relative}: {error}"),
        })
}

/// Writes `data` as pretty JSON through [`write_text`].
pub fn write_json<T: Serialize>(file: &Path, data: &T) -> anyhow::Result<()> {
    write_text(file, &serde_json::to_string_pretty(data)?)
}

/// Writes `text` to `file` atomically, creating its folder.
pub fn write_text(file: &Path, text: &str) -> anyhow::Result<()> {
    if let Some(dir) = file.parent() {
        ensure_dir(dir);
    }
    aidp_util::fs::write_atomic(file, text.as_bytes())?;
    Ok(())
}

/// Appends one record to a JSONL log; failures are logged, never returned.
pub fn append_jsonl<T: Serialize>(file: &Path, obj: &T) {
    if let Some(dir) = file.parent() {
        ensure_dir(dir);
    }
    let mut handle = match fs::OpenOptions::new().create(true).append(true).open(file) {
        Ok(handle) => handle,
        Err(error) => {
            warn_append_failure(file, &error);
            return;
        }
    };
    match serde_json::to_string(obj) {
        Ok(line) => {
            if let Err(error) = writeln!(handle, "{line}") {
                warn_append_failure(file, &error);
            }
        }
        Err(error) => warn_append_failure(file, &error),
    }
}

/// Message logged when a jsonl append fails.
pub const APPEND_FAILED_MESSAGE: &str = "append_jsonl failed";

fn warn_append_failure(file: &Path, error: &dyn std::fmt::Display) {
    tracing::warn!(
        path = %file.display(),
        error = %error,
        "{APPEND_FAILED_MESSAGE}"
    );
}

/// Most bytes [`read_jsonl_bounded`] scans back from the end of a log.
pub const MAX_SCAN_BYTES: u64 = 8 * 1024 * 1024;

/// Size of each backward read performed by [`read_jsonl_bounded`].
const CHUNK_SIZE: u64 = 64 * 1024;

const CARRIAGE_RETURN: &[u8] = b"\r";

/// Records read from a JSONL log, oldest first; `truncated` is true when
/// the scan stopped at [`MAX_SCAN_BYTES`] before the start of the file.
pub struct JsonlRead<T> {
    pub items: Vec<T>,
    pub truncated: bool,
}

/// Every record of a JSONL log, oldest first. Reads at most the last
/// [`MAX_SCAN_BYTES`] of the file; see [`read_jsonl_bounded`].
pub fn read_jsonl<T: DeserializeOwned>(file: &Path) -> Vec<T> {
    read_jsonl_bounded(file).items
}

/// One page of a JSONL log read forward: the records, the lines consumed after the skipped ones
/// and the byte offset after the last consumed line (`None` when the file ended inside the skip).
pub struct JsonlPage<T> {
    pub items: Vec<T>,
    pub lines: usize,
    pub offset: Option<u64>,
}

/// Up to `limit` records of a JSONL log, starting at byte `offset` when known, else after the
/// first `skip` non-blank lines. A last line still being written is left for the next read;
/// malformed lines are consumed without yielding a record.
pub fn read_jsonl_page<T: DeserializeOwned>(
    file: &Path,
    offset: Option<u64>,
    skip: usize,
    limit: usize,
) -> JsonlPage<T> {
    let mut position = offset.unwrap_or(0);
    let mut to_skip = if offset.is_some() { 0 } else { skip };
    let mut page = JsonlPage {
        items: Vec::new(),
        lines: 0,
        offset: None,
    };
    let Ok(mut handle) = fs::File::open(file) else {
        return page;
    };
    if handle.seek(SeekFrom::Start(position)).is_err() {
        return page;
    }
    let mut reader = std::io::BufReader::new(handle);
    let mut line = Vec::new();
    while page.lines < limit {
        line.clear();
        let read = match std::io::BufRead::read_until(&mut reader, b'\n', &mut line) {
            Ok(read) if read > 0 && line.last() == Some(&b'\n') => read,
            _ => break,
        };
        position += read as u64;
        let text = String::from_utf8_lossy(&line);
        let text = text.trim();
        if text.is_empty() {
            continue;
        }
        if to_skip > 0 {
            to_skip -= 1;
            continue;
        }
        page.lines += 1;
        if let Ok(item) = serde_json::from_str(text) {
            page.items.push(item);
        }
    }
    page.offset = (to_skip == 0).then_some(position);
    page
}

/// Records of the last [`MAX_SCAN_BYTES`] of a JSONL log, oldest first,
/// scanned backwards in [`CHUNK_SIZE`] chunks. Blank and malformed lines
/// are skipped, a trailing `\r` is stripped, and when the window stops
/// before the start of the file its first (possibly partial) line is
/// dropped. A missing or unreadable file yields no items.
pub fn read_jsonl_bounded<T: DeserializeOwned>(file: &Path) -> JsonlRead<T> {
    let (mut items, truncated) = scan_newest_first(file, usize::MAX);
    items.reverse();
    JsonlRead { items, truncated }
}

/// The last `limit` records of a JSONL log, newest first; older lines are not parsed.
pub fn read_jsonl_newest<T: DeserializeOwned>(file: &Path, limit: usize) -> Vec<T> {
    scan_newest_first(file, limit).0
}

/// [`read_jsonl_bounded`] newest first, stopping at `limit` records.
fn scan_newest_first<T: DeserializeOwned>(file: &Path, limit: usize) -> (Vec<T>, bool) {
    let Ok(mut handle) = fs::File::open(file) else {
        return (Vec::new(), false);
    };
    let Ok(metadata) = handle.metadata() else {
        return (Vec::new(), false);
    };
    let mut newest_first: Vec<T> = Vec::new();
    let mut carry: Vec<u8> = Vec::new();
    let mut position = metadata.len();
    let mut scanned: u64 = 0;
    while position > 0 && scanned < MAX_SCAN_BYTES && newest_first.len() < limit {
        let read_len = CHUNK_SIZE.min(position);
        let start = position - read_len;
        let Some(mut chunk) = read_chunk(&mut handle, start, read_len) else {
            break;
        };
        scanned += read_len;
        position = start;
        chunk.extend_from_slice(&carry);
        let complete_region = if start > 0 {
            let Some(first_newline) = chunk.iter().position(|&byte| byte == b'\n') else {
                carry = chunk;
                continue;
            };
            carry = chunk[..first_newline].to_vec();
            chunk.split_off(first_newline + 1)
        } else {
            carry.clear();
            chunk
        };
        collect_lines_newest_first(&complete_region, &mut newest_first, limit);
    }
    (newest_first, position > 0)
}

/// Reads `len` bytes of `handle` starting at `start`, or `None` on any I/O error.
fn read_chunk(handle: &mut fs::File, start: u64, len: u64) -> Option<Vec<u8>> {
    handle.seek(SeekFrom::Start(start)).ok()?;
    let mut buffer = vec![0u8; usize::try_from(len).ok()?];
    handle.read_exact(&mut buffer).ok()?;
    Some(buffer)
}

/// Parses the complete lines of `region` from last to first into `sink`.
fn collect_lines_newest_first<T: DeserializeOwned>(region: &[u8], sink: &mut Vec<T>, limit: usize) {
    for line in region.split(|&byte| byte == b'\n').rev() {
        if sink.len() >= limit {
            return;
        }
        let line = line.strip_suffix(CARRIAGE_RETURN).unwrap_or(line);
        if line.iter().all(u8::is_ascii_whitespace) {
            continue;
        }
        if let Ok(item) = serde_json::from_slice::<T>(line) {
            sink.push(item);
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/store_tests.rs"]
mod store_tests;
