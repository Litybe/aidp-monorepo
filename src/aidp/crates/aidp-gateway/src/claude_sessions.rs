//! Lists the Claude Code transcripts stored under `~/.claude/projects/<slug>/`.

use crate::models::claude_session_summary::ClaudeSessionSummary;
use crate::models::constants::prompt_tags::{BLOCK_TAGS, UNWRAP_TAGS};
use crate::models::enums::content_part_type::ContentPartType;
use crate::models::enums::stream_message_type::StreamMessageType;
use crate::models::external_session::ExternalSession;
use crate::models::transcript_line::TranscriptLine;
use crate::models::transcript_message::TranscriptMessage;
use crate::models::transcript_part::TranscriptPart;
use crate::session_error::SessionError;
use serde::Deserialize;
use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Instant, SystemTime};

const CLAUDE_DIR: &str = ".claude";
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

const APPDATA_ENV: &str = "APPDATA";
const LOCALAPPDATA_ENV: &str = "LOCALAPPDATA";

fn path_components(path: &str) -> Vec<String> {
    let plain = aidp_state::plain_path_str(path);
    plain
        .split(['/', '\\'])
        .filter(|part| !part.is_empty())
        .map(|part| {
            if cfg!(windows) {
                part.to_lowercase()
            } else {
                part.to_string()
            }
        })
        .collect()
}

/// True when `cwd` is one of `roots` or inside it, compared by path components.
pub fn is_under_any(cwd: &str, roots: &[&Path]) -> bool {
    let cwd = path_components(cwd);
    roots.iter().any(|root| {
        let root = path_components(&root.to_string_lossy());
        !root.is_empty() && cwd.starts_with(&root)
    })
}

/// True for a session whose `cwd` lives in the vault or in `%APPDATA%` / `%LOCALAPPDATA%`.
/// An empty `cwd` is kept.
pub fn hidden_session_cwd(cwd: &str, vault: &Path) -> bool {
    let app_dirs: Vec<PathBuf> = [APPDATA_ENV, LOCALAPPDATA_ENV]
        .iter()
        .filter_map(std::env::var_os)
        .map(PathBuf::from)
        .collect();
    let mut roots: Vec<&Path> = app_dirs.iter().map(PathBuf::as_path).collect();
    roots.push(vault);
    is_under_any(cwd, &roots)
}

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

fn slug_dir(home: &Path, project_path: &str) -> PathBuf {
    home.join(CLAUDE_DIR)
        .join(PROJECTS_DIR)
        .join(slug_for(project_path))
}

fn valid_id(id: &str) -> bool {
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
pub fn list(home: &Path, project_path: &str) -> Vec<ExternalSession> {
    let Ok(entries) = fs::read_dir(slug_dir(home, project_path)) else {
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
pub fn find(home: &Path, project_path: &str, id: &str) -> Result<ExternalSession, SessionError> {
    if !valid_id(id) {
        return Err(SessionError::NotFound(INVALID_ID_MESSAGE.to_string()));
    }
    let file = slug_dir(home, project_path).join(format!("{id}.{TRANSCRIPT_EXT}"));
    if !file.is_file() {
        return Err(SessionError::NotFound(UNKNOWN_SESSION_MESSAGE.to_string()));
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

/// The summary of one transcript, or `None` for a headless, sub-agent or user-less file.
fn summarize(file: &Path, modified: String) -> Option<ClaudeSessionSummary> {
    let id = file.file_stem()?.to_str()?.to_string();
    let mut first: Option<HeadRecord> = None;
    let mut prompt = None;
    let lines = BufReader::new(fs::File::open(file).ok()?).lines();
    for line in lines.map_while(Result::ok).take(MAX_HEAD_LINES) {
        let Ok(mut record) = serde_json::from_str::<HeadRecord>(&line) else {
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
    Some(ClaudeSessionSummary {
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

type CacheEntry = (SystemTime, u64, Option<ClaudeSessionSummary>);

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
    /// Every interactive session under `home/.claude/projects/*/`, newest first.
    pub fn list_all(&mut self, home: &Path) -> Vec<ClaudeSessionSummary> {
        let started = Instant::now();
        self.parsed = 0;
        self.scanned = 0;
        let mut found: Vec<(SystemTime, ClaudeSessionSummary)> = Vec::new();
        let projects = fs::read_dir(home.join(CLAUDE_DIR).join(PROJECTS_DIR));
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
                let fresh =
                    matches!(self.cache.get(&path), Some((t, n, _)) if *t == time && *n == size);
                if !fresh {
                    self.parsed += 1;
                    let modified = chrono::DateTime::<chrono::Utc>::from(time).to_rfc3339();
                    let summary = summarize(&path, modified);
                    self.cache.insert(path.clone(), (time, size, summary));
                }
                if let Some((_, _, Some(summary))) = self.cache.get(&path) {
                    found.push((time, summary.clone()));
                }
            }
        }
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

/// Every interactive Claude Code session on this machine, through the process-wide cache.
pub fn list_all(home: &Path) -> Vec<ClaudeSessionSummary> {
    static SCAN: OnceLock<Mutex<SessionScan>> = OnceLock::new();
    let mut scan = SCAN
        .get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    scan.list_all(home)
}

#[cfg(test)]
#[path = "../tests/unit/claude_sessions_tests.rs"]
mod tests;
