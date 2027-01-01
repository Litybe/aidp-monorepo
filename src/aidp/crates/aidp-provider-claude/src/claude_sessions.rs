//! Lists the Claude Code transcripts stored under `<transcripts dir>/<slug>/`.

use crate::claude_paths::project_slug;
use crate::models::constants::claude_workspace::TRANSCRIPT_EXT;
use crate::models::constants::prompt_tags::{BLOCK_TAGS, UNWRAP_TAGS};
use crate::models::constants::session_scan::{MAX_HEAD_LINE_BYTES, SESSION_CACHE_FILE};
use crate::models::model_cost::ModelCost;
use crate::models::session_cache_record::SessionCacheRecord;
use crate::models::transcript_line::TranscriptLine;
use crate::transcript;
use aidp_agents::{
    models::enums::agent_error::AgentError, ExternalSession, ExternalSessionSummary,
};
use aidp_util::sync::{lock, try_lock};
use serde::Deserialize;
use std::collections::HashMap;
use std::fs;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime};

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

pub(crate) fn slug_dir(projects_dir: &Path, project_path: &str) -> PathBuf {
    projects_dir.join(project_slug(project_path))
}

/// The one rule of a session id: up to [`MAX_ID_LEN`] letters, digits and `-`.
pub(crate) fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_ID_LEN
        && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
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
            .filter_map(transcript::text_part)
            .map(|text| clean_prompt(&text))
            .find(|text| !text.is_empty()),
        _ => None,
    };
    cleaned.filter(|text| !text.is_empty())
}

fn prompt_of(line: &str) -> Option<String> {
    let value = serde_json::from_str::<serde_json::Value>(line).ok()?;
    if transcript::is_aside(&value) {
        return None;
    }
    let parsed = TranscriptLine::deserialize(value).ok()?;
    if parsed.kind.as_deref() != Some(USER_RECORD) {
        return None;
    }
    let text = text_of(&parsed.message?.content?)?;
    Some(text.chars().take(MAX_PROMPT_CHARS).collect())
}

fn first_prompt(file: &Path) -> String {
    let Ok(handle) = fs::File::open(file) else {
        return String::new();
    };
    transcript::lines(BufReader::new(handle), MAX_HEAD_LINE_BYTES)
        .flatten()
        .find_map(|line| prompt_of(&line))
        .unwrap_or_default()
}

fn describe(file: &Path, id: String) -> (SystemTime, ExternalSession) {
    let time = fs::metadata(file)
        .and_then(|m| m.modified())
        .unwrap_or(SystemTime::UNIX_EPOCH);
    let modified = aidp_util::time::iso_millis(time.into());
    let session = ExternalSession {
        id,
        first_prompt: first_prompt(file),
        modified,
    };
    (time, session)
}

/// Transcripts of one project, newest first. A missing directory yields an empty list.
pub fn list(projects_dir: &Path, project_path: &str) -> Vec<ExternalSession> {
    let Ok(entries) = fs::read_dir(slug_dir(projects_dir, project_path)) else {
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
    projects_dir: &Path,
    project_path: &str,
    id: &str,
) -> Result<ExternalSession, AgentError> {
    if !valid_id(id) {
        return Err(AgentError::NotFound(INVALID_ID_MESSAGE.to_string()));
    }
    let file = slug_dir(projects_dir, project_path).join(format!("{id}.{TRANSCRIPT_EXT}"));
    if !file.is_file() {
        return Err(AgentError::NotFound(UNKNOWN_SESSION_MESSAGE.to_string()));
    }
    Ok(describe(&file, id.to_string()).1)
}

/// The costliest model of a cost record's `modelUsage`, else its first one.
fn main_model(usage: &serde_json::Map<String, serde_json::Value>) -> Option<String> {
    let cost = |value: &serde_json::Value| crate::claude_stream::read::<ModelCost>(value).cost_usd;
    usage
        .iter()
        .max_by(|a, b| cost(a.1).total_cmp(&cost(b.1)))
        .map(|(name, _)| name.clone())
}

fn read_tail_record(file: &Path) -> Option<TranscriptLine> {
    let mut handle = fs::File::open(file).ok()?;
    let len = handle.metadata().ok()?.len();
    handle
        .seek(SeekFrom::Start(len.saturating_sub(TAIL_BYTES)))
        .ok()?;
    let mut tail = Vec::new();
    handle.read_to_end(&mut tail).ok()?;
    let text = String::from_utf8_lossy(&tail);
    let record: TranscriptLine = serde_json::from_str(text.trim_end().rsplit('\n').next()?).ok()?;
    (record.kind.as_deref() == Some(COST_RECORD)).then_some(record)
}

/// The summary of one transcript, or `None` for a headless, sub-agent or user-less file.
fn summarize(file: &Path, modified: String) -> Option<ExternalSessionSummary> {
    let id = file.file_stem()?.to_str()?.to_string();
    let mut first: Option<TranscriptLine> = None;
    let mut prompt = None;
    let reader = BufReader::new(fs::File::open(file).ok()?);
    for line in transcript::lines(reader, MAX_HEAD_LINE_BYTES).take(MAX_HEAD_LINES) {
        let Some(line) = line else { continue };
        let Ok(value) = serde_json::from_str::<serde_json::Value>(&line) else {
            continue;
        };
        let aside = transcript::is_aside(&value);
        let Ok(mut record) = TranscriptLine::deserialize(value) else {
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
        if aside {
            continue;
        }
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
        write_cache(file, &self.records())
    }

    fn records(&self) -> Vec<SessionCacheRecord> {
        self.cache
            .iter()
            .map(|(path, (time, size, summary))| SessionCacheRecord {
                path: path.to_string_lossy().into_owned(),
                mtime_nanos: nanos_of(*time),
                size: *size,
                summary: summary.clone(),
            })
            .collect()
    }

    /// Every interactive session under `projects_dir/*/`, newest first.
    pub fn list_all(&mut self, projects_dir: &Path) -> Vec<ExternalSessionSummary> {
        let started = Instant::now();
        self.parsed = 0;
        self.scanned = 0;
        let mut previous = std::mem::take(&mut self.cache);
        let mut found: Vec<(SystemTime, ExternalSessionSummary)> = Vec::new();
        let projects = fs::read_dir(projects_dir);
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
                        let modified = aidp_util::time::iso_millis(time.into());
                        (time, size, summarize(&path, modified))
                    }
                };
                if let Some(summary) = &entry.2 {
                    found.push((time, summary.clone()));
                }
                self.cache.insert(path, entry);
            }
        }
        previous.retain(|path, _| !path.starts_with(projects_dir));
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

fn write_cache(file: &Path, records: &[SessionCacheRecord]) -> std::io::Result<()> {
    aidp_util::fs::write_atomic(file, &serde_json::to_vec(records)?)
}

fn cache_file() -> Option<PathBuf> {
    Some(aidp_core::gateway_state_dir()?.join(SESSION_CACHE_FILE))
}

static SCAN: OnceLock<Mutex<SessionScan>> = OnceLock::new();
/// The previous listing with the folder it scanned: a caller of another one never gets it.
static LAST: Mutex<Option<(PathBuf, Vec<ExternalSessionSummary>)>> = Mutex::new(None);

/// Every interactive Claude Code session on this machine, through the process-wide cache.
/// One scan runs at a time; a caller arriving meanwhile gets the previous result at once.
pub fn list_all(projects_dir: &Path) -> Vec<ExternalSessionSummary> {
    let cell = SCAN.get_or_init(|| {
        Mutex::new(cache_file().map_or_else(SessionScan::default, |f| SessionScan::load(&f)))
    });
    let mut scan = match try_lock(cell) {
        Some(scan) => scan,
        None => {
            let last = lock(&LAST).clone();
            match last {
                Some((last_dir, last)) if last_dir == projects_dir => return last,
                _ => lock(cell),
            }
        }
    };
    let listed = scan.list_all(projects_dir);
    let records = (scan.parsed > 0).then(|| scan.records());
    *lock(&LAST) = Some((projects_dir.to_path_buf(), listed.clone()));
    drop(scan);
    if let Some((records, file)) = records.zip(cache_file()) {
        if let Err(error) = write_cache(&file, &records) {
            tracing::warn!(%error, "could not persist the claude session cache");
        }
    }
    listed
}

#[cfg(test)]
#[path = "../tests/unit/claude_sessions_tests.rs"]
mod tests;
