//! Lists the Claude Code transcripts stored under `<config dir>/projects/<slug>/`, `~/.claude` by default.

use crate::models::constants::prompt_tags::{BLOCK_TAGS, UNWRAP_TAGS};
use crate::models::constants::session_scan::{
    GATEWAY_DIR_ENV, GATEWAY_DIR_NAME, HOME_AIDP_DIR, MAX_HEAD_LINE_BYTES, SESSION_CACHE_FILE,
    SESSION_CACHE_TEMP_EXT,
};
use crate::models::enums::content_part_type::ContentPartType;
use crate::models::enums::StreamMessageType;
use crate::models::session_cache_record::SessionCacheRecord;
use crate::models::transcript_line::TranscriptLine;
use crate::models::transcript_message::TranscriptMessage;
use crate::models::transcript_part::TranscriptPart;
use aidp_agents::{AgentError, ExternalSession, ExternalSessionSummary};
use serde::Deserialize;
use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime};

const PROJECTS_DIR: &str = "projects";
const TRANSCRIPT_EXT: &str = "jsonl";
const SLUG_SEPARATOR: char = '-';
const MAX_PROMPT_CHARS: usize = 60;
const MAX_LISTED_PROMPT_CHARS: usize = 200;
const MAX_HEAD_LINES: usize = 60;
const TAIL_BYTES: u64 = 8192;
const HEADLESS_ENTRYPOINT: &str = "sdk-cli";
const USER_RECORD: &str = "user";
const COST_RECORD: &str = "cost-state";
const MAX_ID_LEN: usize = 64;
const INVALID_ID_MESSAGE: &str = "invalid session id";
const UNKNOWN_SESSION_MESSAGE: &str = "external session not found";

/// Claude Code's directory name for a project path: non-alphanumerics become `-`.
pub fn slug_for(project_path: &str) -> String {
    project_path
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c
            } else {
                SLUG_SEPARATOR
            }
        })
        .collect()
}

pub(crate) fn slug_dir(config_dir: &Path, project_path: &str) -> PathBuf {
    config_dir.join(PROJECTS_DIR).join(slug_for(project_path))
}

pub(crate) fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_ID_LEN
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == SLUG_SEPARATOR)
}

/// The text of a part when it deserializes as a text part; anything else is skipped.
fn text_part(part: &serde_json::Value) -> Option<String> {
    let parsed = TranscriptPart::deserialize(part).ok()?;
    match parsed.kind {
        ContentPartType::Text => parsed.text,
        ContentPartType::Other => None,
    }
}

/// Removes harness tag blocks and unwraps command tags, then collapses whitespace.
/// Any other `<...>` text is kept.
pub fn clean_prompt(text: &str) -> String {
    let mut kept = String::new();
    let mut rest = text;
    while let Some(position) = rest.find('<') {
        kept.push_str(&rest[..position]);
        rest = &rest[position..];
        let after = &rest[1..];
        let closing = after.starts_with('/');
        let named = after.strip_prefix('/').unwrap_or(after);
        let name_len = named
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'))
            .unwrap_or(named.len());
        let name = &named[..name_len];
        let open_end = rest.find('>');
        match open_end {
            Some(end) if !closing && BLOCK_TAGS.contains(&name) => {
                let close = format!("</{name}>");
                let body = &rest[end + 1..];
                rest = body.find(&close).map_or("", |i| &body[i + close.len()..]);
                kept.push(' ');
            }
            Some(end) if UNWRAP_TAGS.contains(&name) => {
                rest = &rest[end + 1..];
                kept.push(' ');
            }
            _ => {
                kept.push('<');
                rest = after;
            }
        }
    }
    kept.push_str(rest);
    kept.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn text_of(content: &serde_json::Value) -> Option<String> {
    let cleaned = match content {
        serde_json::Value::String(text) => Some(clean_prompt(text)),
        serde_json::Value::Array(parts) => parts
            .iter()
            .filter_map(text_part)
            .map(|text| clean_prompt(&text))
            .find(|text| !text.is_empty()),
        _ => None,
    };
    cleaned.filter(|text| !text.is_empty())
}

fn prompt_of(line: &str) -> Option<String> {
    let parsed = serde_json::from_str::<TranscriptLine>(line).ok()?;
    if parsed.kind != Some(StreamMessageType::User) {
        return None;
    }
    let text = text_of(&parsed.message?.content?)?;
    Some(text.chars().take(MAX_PROMPT_CHARS).collect())
}

fn first_prompt(file: &Path) -> String {
    let Ok(handle) = fs::File::open(file) else {
        return String::new();
    };
    BufReader::new(handle)
        .lines()
        .map_while(Result::ok)
        .find_map(|line| prompt_of(&line))
        .unwrap_or_default()
}

fn describe(file: &Path, id: String) -> (SystemTime, ExternalSession) {
    let time = fs::metadata(file)
        .and_then(|m| m.modified())
        .unwrap_or(SystemTime::UNIX_EPOCH);
    let modified = chrono::DateTime::<chrono::Utc>::from(time).to_rfc3339();
    let session = ExternalSession {
        id,
        first_prompt: first_prompt(file),
        modified,
    };
    (time, session)
}

/// Transcripts of one project, newest first. A missing directory yields an empty list.
pub fn list(config_dir: &Path, project_path: &str) -> Vec<ExternalSession> {
    let Ok(entries) = fs::read_dir(slug_dir(config_dir, project_path)) else {
        return Vec::new();
    };
    let mut found: Vec<(SystemTime, ExternalSession)> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().and_then(|e| e.to_str()) == Some(TRANSCRIPT_EXT))
        .filter_map(|path| {
            let id = path.file_stem()?.to_str()?.to_string();
            Some(describe(&path, id))
        })
        .collect();
    found.sort_by_key(|entry| std::cmp::Reverse(entry.0));
    found.into_iter().map(|(_, session)| session).collect()
}

/// One transcript by id; an invalid or unknown id is `NotFound`.
pub fn find(
    config_dir: &Path,
    project_path: &str,
    id: &str,
) -> Result<ExternalSession, AgentError> {
    if !valid_id(id) {
        return Err(AgentError::NotFound(INVALID_ID_MESSAGE.to_string()));
    }
    let file = slug_dir(config_dir, project_path).join(format!("{id}.{TRANSCRIPT_EXT}"));
    if !file.is_file() {
        return Err(AgentError::NotFound(UNKNOWN_SESSION_MESSAGE.to_string()));
    }
    Ok(describe(&file, id.to_string()).1)
}

/// The fields read from a user record (head) or the cost record (last line) of a transcript.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct HeadRecord {
    #[serde(rename = "type")]
    kind: Option<String>,
    cwd: Option<String>,
    git_branch: Option<String>,
    timestamp: Option<String>,
    entrypoint: Option<String>,
    is_sidechain: Option<bool>,
    message: Option<TranscriptMessage>,
    #[serde(rename = "totalCostUSD")]
    total_cost_usd: Option<f64>,
    model_usage: Option<serde_json::Map<String, serde_json::Value>>,
}

/// The costliest model of a cost record's `modelUsage`, else its first one.
fn main_model(usage: &serde_json::Map<String, serde_json::Value>) -> Option<String> {
    let cost = |value: &serde_json::Value| value["costUSD"].as_f64().unwrap_or(0.0);
    usage
        .iter()
        .max_by(|a, b| cost(a.1).total_cmp(&cost(b.1)))
        .map(|(name, _)| name.clone())
}

fn read_tail_record(file: &Path) -> Option<HeadRecord> {
    let mut handle = fs::File::open(file).ok()?;
    let len = handle.metadata().ok()?.len();
    handle
        .seek(SeekFrom::Start(len.saturating_sub(TAIL_BYTES)))
        .ok()?;
    let mut tail = Vec::new();
    handle.read_to_end(&mut tail).ok()?;
    let text = String::from_utf8_lossy(&tail);
    let record: HeadRecord = serde_json::from_str(text.trim_end().rsplit('\n').next()?).ok()?;
    (record.kind.as_deref() == Some(COST_RECORD)).then_some(record)
}

/// Reads the next line into `line`; `Some(false)` when it exceeded the cap and was skipped, `None` at the end.
fn next_head_line<R: BufRead>(reader: &mut R, line: &mut Vec<u8>) -> Option<bool> {
    line.clear();
    let read = reader
        .by_ref()
        .take(MAX_HEAD_LINE_BYTES)
        .read_until(b'\n', line)
        .ok()?;
    if read == 0 {
        return None;
    }
    if line.last() == Some(&b'\n') || (read as u64) < MAX_HEAD_LINE_BYTES {
        return Some(true);
    }
    reader.skip_until(b'\n').ok()?;
    Some(false)
}

/// The summary of one transcript, or `None` for a headless, sub-agent or user-less file.
fn summarize(file: &Path, modified: String) -> Option<ExternalSessionSummary> {
    let id = file.file_stem()?.to_str()?.to_string();
    let mut first: Option<HeadRecord> = None;
    let mut prompt = None;
    let mut reader = BufReader::new(fs::File::open(file).ok()?);
    let mut line = Vec::new();
    for _ in 0..MAX_HEAD_LINES {
        match next_head_line(&mut reader, &mut line) {
            None => break,
            Some(false) => continue,
            Some(true) => {}
        }
        let Ok(mut record) = serde_json::from_slice::<HeadRecord>(&line) else {
            continue;
        };
        if record.kind.as_deref() != Some(USER_RECORD) {
            continue;
        }
        if first.is_none() && record.is_sidechain == Some(true) {
            return None;
        }
        let message = record.message.take();
        first.get_or_insert(record);
        prompt = message
            .and_then(|m| text_of(&m.content?))
            .map(|text| {
                text.chars()
                    .take(MAX_LISTED_PROMPT_CHARS)
                    .collect::<String>()
            })
            .filter(|text| !text.is_empty());
        if prompt.is_some() {
            break;
        }
    }
    let head = first?;
    let entrypoint = head.entrypoint.unwrap_or_default();
    if entrypoint == HEADLESS_ENTRYPOINT {
        return None;
    }
    let tail = read_tail_record(file);
    Some(ExternalSessionSummary {
        id,
        cwd: head.cwd.unwrap_or_default(),
        git_branch: head.git_branch,
        first_prompt: prompt.unwrap_or_default(),
        started: head.timestamp,
        modified,
        entrypoint,
        cost_usd: tail.as_ref().and_then(|t| t.total_cost_usd),
        model: tail.and_then(|t| main_model(&t.model_usage?)),
    })
}

type CacheEntry = (SystemTime, u64, Option<ExternalSessionSummary>);

fn nanos_of(time: SystemTime) -> u64 {
    time.duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos() as u64)
}

/// Parsed transcripts keyed by path, valid while mtime and size are unchanged.
#[derive(Default)]
pub struct SessionScan {
    cache: HashMap<PathBuf, CacheEntry>,
    /// Files parsed (not served from the cache) by the last listing.
    pub parsed: usize,
    /// `.jsonl` files seen by the last listing.
    pub scanned: usize,
}

impl SessionScan {
    /// A scan seeded with the cache persisted in `file`; a missing or unreadable file seeds nothing.
    pub fn load(file: &Path) -> Self {
        let records = fs::read(file)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Vec<SessionCacheRecord>>(&bytes).ok())
            .unwrap_or_default();
        let cache = records
            .into_iter()
            .map(|r| {
                let time = SystemTime::UNIX_EPOCH + Duration::from_nanos(r.mtime_nanos);
                (PathBuf::from(r.path), (time, r.size, r.summary))
            })
            .collect();
        Self {
            cache,
            ..Self::default()
        }
    }

    /// Writes the cache to `file` through a temporary file and a rename.
    pub fn save(&self, file: &Path) -> std::io::Result<()> {
        let records: Vec<SessionCacheRecord> = self
            .cache
            .iter()
            .map(|(path, (time, size, summary))| SessionCacheRecord {
                path: path.to_string_lossy().into_owned(),
                mtime_nanos: nanos_of(*time),
                size: *size,
                summary: summary.clone(),
            })
            .collect();
        let temp = file.with_extension(SESSION_CACHE_TEMP_EXT);
        fs::write(&temp, serde_json::to_vec(&records)?)?;
        fs::rename(&temp, file)
    }

    /// Every interactive session under `config_dir/projects/*/`, newest first.
    pub fn list_all(&mut self, config_dir: &Path) -> Vec<ExternalSessionSummary> {
        let started = Instant::now();
        self.parsed = 0;
        self.scanned = 0;
        let mut previous = std::mem::take(&mut self.cache);
        let mut found: Vec<(SystemTime, ExternalSessionSummary)> = Vec::new();
        let root = config_dir.join(PROJECTS_DIR);
        let projects = fs::read_dir(&root);
        for folder in projects.into_iter().flatten().filter_map(Result::ok) {
            let Ok(files) = fs::read_dir(folder.path()) else {
                continue;
            };
            for path in files.filter_map(Result::ok).map(|e| e.path()) {
                if path.extension().and_then(|e| e.to_str()) != Some(TRANSCRIPT_EXT) {
                    continue;
                }
                let Ok(meta) = fs::metadata(&path) else {
                    continue;
                };
                if !meta.is_file() {
                    continue;
                }
                self.scanned += 1;
                let time = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
                let size = meta.len();
                let entry = match previous.remove(&path) {
                    Some(entry) if entry.0 == time && entry.1 == size => entry,
                    _ => {
                        self.parsed += 1;
                        let modified = chrono::DateTime::<chrono::Utc>::from(time).to_rfc3339();
                        (time, size, summarize(&path, modified))
                    }
                };
                if let Some(summary) = &entry.2 {
                    found.push((time, summary.clone()));
                }
                self.cache.insert(path, entry);
            }
        }
        previous.retain(|path, _| !path.starts_with(&root));
        self.cache.extend(previous);
        found.sort_by_key(|entry| std::cmp::Reverse(entry.0));
        tracing::info!(
            scanned = self.scanned,
            parsed = self.parsed,
            returned = found.len(),
            elapsed_ms = started.elapsed().as_millis() as u64,
            "listed claude sessions"
        );
        found.into_iter().map(|(_, summary)| summary).collect()
    }
}

fn cache_file() -> Option<PathBuf> {
    let state_dir = std::env::var(GATEWAY_DIR_ENV)
        .ok()
        .filter(|dir| !dir.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            aidp_util::paths::home_dir().map(|h| h.join(HOME_AIDP_DIR).join(GATEWAY_DIR_NAME))
        })?;
    Some(state_dir.join(SESSION_CACHE_FILE))
}

static SCAN: OnceLock<Mutex<SessionScan>> = OnceLock::new();
/// The previous listing with the folder it scanned: a caller of another one never gets it.
static LAST: Mutex<Option<(PathBuf, Vec<ExternalSessionSummary>)>> = Mutex::new(None);

/// Every interactive Claude Code session on this machine, through the process-wide cache.
/// One scan runs at a time; a caller arriving meanwhile gets the previous result at once.
pub fn list_all(config_dir: &Path) -> Vec<ExternalSessionSummary> {
    let cell = SCAN.get_or_init(|| {
        Mutex::new(cache_file().map_or_else(SessionScan::default, |f| SessionScan::load(&f)))
    });
    let mut scan = match cell.try_lock() {
        Ok(scan) => scan,
        Err(std::sync::TryLockError::Poisoned(e)) => e.into_inner(),
        Err(std::sync::TryLockError::WouldBlock) => {
            let last = LAST.lock().unwrap_or_else(|e| e.into_inner()).clone();
            match last {
                Some((last_dir, last)) if last_dir == config_dir => return last,
                _ => cell.lock().unwrap_or_else(|e| e.into_inner()),
            }
        }
    };
    let listed = scan.list_all(config_dir);
    if scan.parsed > 0 {
        if let Some(file) = cache_file() {
            if let Err(error) = scan.save(&file) {
                tracing::warn!(%error, "could not persist the claude session cache");
            }
        }
    }
    *LAST.lock().unwrap_or_else(|e| e.into_inner()) =
        Some((config_dir.to_path_buf(), listed.clone()));
    listed
}

#[cfg(test)]
#[path = "../tests/unit/claude_sessions_tests.rs"]
mod tests;
