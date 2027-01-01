//! Reads run usage from Claude Code transcripts: where they live and how their JSONL is shaped.

use crate::models::claude_usage_reader::ClaudeUsageReader;
use crate::models::constants::claude_usage::*;
use crate::models::constants::claude_workspace::{HOME_TRANSCRIPTS_DIR, TRANSCRIPTS_ENV};
use crate::models::usage_block::UsageBlock;
use crate::models::usage_line::UsageLine;
use crate::models::usage_root_line::UsageRootLine;
use aidp_core::tokens::{AgentUsage, TokenUsage};
use aidp_core::usage_reader::UsageReader;
use regex::Regex;
use std::collections::BTreeMap;
use std::io::BufRead;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// Aggregates a transcript's token usage, the last line of each `message.id` winning:
/// streaming replays an id with growing output while input and cache stay frozen.
pub fn extract_from_agent_jsonl(jsonl_path: &Path) -> anyhow::Result<TokenUsage> {
    let file = std::fs::File::open(jsonl_path)
        .map_err(|e| anyhow::anyhow!("open {}: {e}", jsonl_path.display()))?;
    let reader = std::io::BufReader::new(file);

    let mut by_id: BTreeMap<String, UsageBlock> = BTreeMap::new();

    for (idx, line) in reader.lines().enumerate() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let Ok(parsed) = serde_json::from_str::<UsageLine>(&line) else {
            continue;
        };
        let Some(msg) = parsed.message else { continue };
        let Some(u) = msg.usage else { continue };
        let key = msg
            .id
            .unwrap_or_else(|| format!("{UNIDENTIFIED_MESSAGE_PREFIX}{idx}"));
        by_id.insert(key, u);
    }

    let mut usage = TokenUsage::default();
    for u in by_id.values() {
        usage.input_tokens += u.input_tokens;
        usage.output_tokens += u.output_tokens;
        usage.cache_creation_input_tokens += u.cache_creation_input_tokens;
        usage.cache_read_input_tokens += u.cache_read_input_tokens;
        if let Some(cc) = &u.cache_creation {
            usage.cache_creation_5m_tokens += cc.ephemeral_5m_input_tokens;
            usage.cache_creation_1h_tokens += cc.ephemeral_1h_input_tokens;
        }
    }

    usage.total_tokens = usage.input_tokens + usage.output_tokens;
    usage.billable_total = usage.input_tokens
        + usage.output_tokens
        + usage.cache_creation_input_tokens
        + usage.cache_read_input_tokens;
    Ok(usage)
}

pub fn find_agent_jsonl(
    claude_projects_dir: &Path,
    session_id: &str,
    agent_id: &str,
) -> anyhow::Result<std::path::PathBuf> {
    for entry in std::fs::read_dir(claude_projects_dir)
        .map_err(|e| anyhow::anyhow!("read {}: {e}", claude_projects_dir.display()))?
    {
        let entry = entry?;
        let subagent_dir = entry.path().join(session_id).join(SUBAGENTS_DIR);

        let flat = subagent_dir.join(format!("{AGENT_FILE_PREFIX}{agent_id}.{JSONL_EXTENSION}"));
        if flat.exists() {
            return Ok(flat);
        }

        let workflows_dir = subagent_dir.join(WORKFLOWS_DIR);
        if let Ok(wf_entries) = std::fs::read_dir(&workflows_dir) {
            for wf in wf_entries.flatten() {
                let candidate = wf
                    .path()
                    .join(format!("{AGENT_FILE_PREFIX}{agent_id}.{JSONL_EXTENSION}"));
                if candidate.exists() {
                    return Ok(candidate);
                }
            }
        }
    }
    anyhow::bail!(
        "agent JSONL not found for session={session_id} agent={agent_id} in {}",
        claude_projects_dir.display()
    )
}

/// Encodes a path as Claude Code names its project directory: each character outside
/// `[A-Za-z0-9-]` becomes `-`. Not injective, so a match is confirmed through the `cwd` field.
fn encode_workspace_path(workspace_root: &Path) -> String {
    workspace_root
        .to_string_lossy()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '-'
            }
        })
        .collect()
}

fn header_regex(cell: &'static OnceLock<Regex>, pattern: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(pattern).unwrap())
}

fn stage_header_regex() -> &'static Regex {
    static CELL: OnceLock<Regex> = OnceLock::new();
    header_regex(&CELL, STAGE_HEADER_PATTERN)
}

fn run_header_regex() -> &'static Regex {
    static CELL: OnceLock<Regex> = OnceLock::new();
    header_regex(&CELL, RUN_HEADER_PATTERN)
}

fn task_header_regex() -> &'static Regex {
    static CELL: OnceLock<Regex> = OnceLock::new();
    header_regex(&CELL, TASK_HEADER_PATTERN)
}

/// Parses one `agent-<id>.jsonl` into an [`AgentUsage`] via the run marker of its first line;
/// `Ok(None)` when it belongs to another run or carries none.
fn parse_agent_file(
    path: &Path,
    agent_id: &str,
    expected_run_id: &str,
) -> anyhow::Result<Option<AgentUsage>> {
    let file =
        std::fs::File::open(path).map_err(|e| anyhow::anyhow!("open {}: {e}", path.display()))?;
    let reader = std::io::BufReader::new(file);

    let mut by_id: BTreeMap<String, UsageBlock> = BTreeMap::new();
    let mut session_id: Option<String> = None;
    let mut model: Option<String> = None;
    let mut stage: Option<String> = None;
    let mut task_id: Option<String> = None;
    let mut run_id: Option<String> = None;
    let mut first_ts: Option<String> = None;
    let mut last_ts: Option<String> = None;
    let mut messages: u32 = 0;

    for (idx, line) in reader.lines().enumerate() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let Ok(parsed) = serde_json::from_str::<UsageRootLine>(&line) else {
            continue;
        };

        if session_id.is_none() {
            session_id = parsed.session_id.clone();
        }
        if let Some(ts) = &parsed.timestamp {
            if first_ts.is_none() {
                first_ts = Some(ts.clone());
            }
            last_ts = Some(ts.clone());
        }

        if idx == 0 {
            if let Some(msg) = &parsed.message {
                if let Some(content) = msg.content.as_ref().and_then(serde_json::Value::as_str) {
                    for l in content.lines() {
                        if let Some(v) = l.strip_prefix(RUN_MARKER) {
                            run_id = Some(v.trim().to_string());
                        } else if let Some(v) = l.strip_prefix(STAGE_MARKER) {
                            stage = Some(v.trim().to_string());
                        }
                    }
                    if run_id.is_none() {
                        if let Some(c) = run_header_regex().captures(content) {
                            run_id = c.get(1).map(|m| m.as_str().to_string());
                        }
                    }
                    if stage.is_none() {
                        if let Some(c) = stage_header_regex().captures(content) {
                            stage = c.get(1).map(|m| m.as_str().to_string());
                        }
                    }
                    if let Some(c) = task_header_regex().captures(content) {
                        task_id = c.get(1).map(|m| m.as_str().to_string());
                    }
                }
            }
        }

        if let Some(msg) = parsed.message {
            messages += 1;
            if model.is_none() {
                model = msg.model.clone();
            }
            if let Some(u) = msg.usage {
                let key = msg
                    .id
                    .unwrap_or_else(|| format!("{UNIDENTIFIED_MESSAGE_PREFIX}{idx}"));
                by_id.insert(key, u);
            }
        }
    }

    let Some(run_id) = run_id else {
        return Ok(None);
    };
    if run_id != expected_run_id {
        return Ok(None);
    }

    let mut usage = TokenUsage::default();
    for u in by_id.values() {
        usage.input_tokens += u.input_tokens;
        usage.output_tokens += u.output_tokens;
        usage.cache_creation_input_tokens += u.cache_creation_input_tokens;
        usage.cache_read_input_tokens += u.cache_read_input_tokens;
        if let Some(cc) = &u.cache_creation {
            usage.cache_creation_5m_tokens += cc.ephemeral_5m_input_tokens;
            usage.cache_creation_1h_tokens += cc.ephemeral_1h_input_tokens;
        }
    }
    usage.total_tokens = usage.input_tokens + usage.output_tokens;
    usage.billable_total = usage.input_tokens
        + usage.output_tokens
        + usage.cache_creation_input_tokens
        + usage.cache_read_input_tokens;

    let agent_type =
        std::fs::read_to_string(path.with_extension("").with_extension(META_EXTENSION))
            .ok()
            .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
            .and_then(|v| {
                v.get(AGENT_TYPE_FIELD)
                    .and_then(|x| x.as_str())
                    .map(|s| s.to_string())
            });

    Ok(Some(AgentUsage {
        agent_id: agent_id.to_string(),
        wf_run_id: Some(run_id),
        session_id,
        stage,
        task_id,
        model,
        agent_type,
        usage,
        messages,
        first_ts,
        last_ts,
    }))
}

fn agent_id_from_filename(path: &Path) -> Option<String> {
    let stem = path.file_stem()?.to_string_lossy().to_string();
    stem.strip_prefix(AGENT_FILE_PREFIX).map(|s| s.to_string())
}

/// The [`AgentUsage`] of every `agent-*.jsonl` under `projects_dir` attributed to `run_id`, confirmed
/// by the `cwd` of `workspace_root`; an unreadable or malformed file is skipped.
pub fn scan_run_agents(
    projects_dir: &Path,
    workspace_root: &Path,
    run_id: &str,
) -> Vec<AgentUsage> {
    scan_run_agents_since(projects_dir, workspace_root, run_id, None)
}

/// [`scan_run_agents`] skipping transcripts last written before `run_started_at` (RFC 3339);
/// an unparsable timestamp disables the filter.
pub fn scan_run_agents_since(
    projects_dir: &Path,
    workspace_root: &Path,
    run_id: &str,
    run_started_at: Option<&str>,
) -> Vec<AgentUsage> {
    let not_before: Option<std::time::SystemTime> = run_started_at
        .and_then(|ts| chrono::DateTime::parse_from_rfc3339(ts).ok())
        .map(|dt| dt.with_timezone(&chrono::Utc).into());
    let mut out = Vec::new();
    let encoded = encode_workspace_path(workspace_root);
    let workspace_str = workspace_root.to_string_lossy().to_string();

    let Ok(entries) = std::fs::read_dir(projects_dir) else {
        return out;
    };

    let mut candidate_dirs: Vec<PathBuf> = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name == encoded {
            candidate_dirs.push(entry.path());
        }
    }
    if candidate_dirs.is_empty() {
        if let Ok(entries) = std::fs::read_dir(projects_dir) {
            for entry in entries.flatten() {
                candidate_dirs.push(entry.path());
            }
        }
    }

    for project_dir in candidate_dirs {
        let Ok(session_entries) = std::fs::read_dir(&project_dir) else {
            continue;
        };
        for session_entry in session_entries.flatten() {
            let subagents_dir = session_entry.path().join(SUBAGENTS_DIR);
            let mut jsonl_files: Vec<PathBuf> = Vec::new();

            if let Ok(flat) = std::fs::read_dir(&subagents_dir) {
                for f in flat.flatten() {
                    let p = f.path();
                    if p.extension().is_some_and(|e| e == JSONL_EXTENSION)
                        && p.file_name()
                            .is_some_and(|n| n.to_string_lossy().starts_with(AGENT_FILE_PREFIX))
                    {
                        jsonl_files.push(p);
                    }
                }
            }
            let workflows_dir = subagents_dir.join(WORKFLOWS_DIR);
            if let Ok(wf_dirs) = std::fs::read_dir(&workflows_dir) {
                for wf in wf_dirs.flatten() {
                    if let Ok(files) = std::fs::read_dir(wf.path()) {
                        for f in files.flatten() {
                            let p = f.path();
                            if p.extension().is_some_and(|e| e == JSONL_EXTENSION)
                                && p.file_name().is_some_and(|n| {
                                    n.to_string_lossy().starts_with(AGENT_FILE_PREFIX)
                                })
                            {
                                jsonl_files.push(p);
                            }
                        }
                    }
                }
            }

            for jsonl in jsonl_files {
                let Some(agent_id) = agent_id_from_filename(&jsonl) else {
                    continue;
                };

                if let Some(floor) = not_before {
                    let stale = std::fs::metadata(&jsonl)
                        .and_then(|m| m.modified())
                        .is_ok_and(|mtime| mtime < floor);
                    if stale {
                        continue;
                    }
                }

                if !confirm_cwd(&jsonl, &workspace_str) {
                    continue;
                }

                match parse_agent_file(&jsonl, &agent_id, run_id) {
                    Ok(Some(usage)) => out.push(usage),
                    Ok(None) => {}
                    Err(_) => {}
                }
            }
        }
    }

    out
}

fn confirm_cwd(jsonl_path: &Path, workspace_root: &str) -> bool {
    use std::io::Read;
    let Ok(file) = std::fs::File::open(jsonl_path) else {
        return false;
    };
    let mut prefix = Vec::new();
    if file
        .take(CWD_PREFIX_BYTES)
        .read_to_end(&mut prefix)
        .is_err()
    {
        return false;
    }
    let prefix = String::from_utf8_lossy(&prefix);
    let Some(cwd) = extract_cwd(&prefix) else {
        return false;
    };
    let norm_cwd = cwd.replace('\\', "/");
    let norm_root = workspace_root.replace('\\', "/");
    norm_cwd.eq_ignore_ascii_case(&norm_root)
}

/// The first `"cwd":"<json string>"` of a possibly truncated JSONL prefix, JSON escapes decoded.
fn extract_cwd(prefix: &str) -> Option<String> {
    let after_key = &prefix[prefix.find(CWD_KEY)? + CWD_KEY.len()..];
    let after_colon = after_key.trim_start().strip_prefix(':')?.trim_start();
    let body = after_colon.strip_prefix('"')?;
    let mut end = None;
    let mut escaped = false;
    for (i, c) in body.char_indices() {
        match (escaped, c) {
            (true, _) => escaped = false,
            (false, '\\') => escaped = true,
            (false, '"') => {
                end = Some(i);
                break;
            }
            _ => {}
        }
    }
    serde_json::from_str::<String>(&format!("\"{}\"", &body[..end?])).ok()
}

impl ClaudeUsageReader {
    pub fn new(projects_dir: Option<PathBuf>) -> Self {
        Self { projects_dir }
    }

    /// The configured directory, else the env override, else the home one; the latter two must exist.
    fn resolve_dir(&self) -> Option<PathBuf> {
        if let Some(dir) = &self.projects_dir {
            return Some(dir.clone());
        }
        if let Ok(overridden) = std::env::var(TRANSCRIPTS_ENV) {
            let dir = PathBuf::from(overridden);
            return dir.is_dir().then_some(dir);
        }
        let home = std::env::var(HOME_ENV_PRIMARY)
            .or_else(|_| std::env::var(HOME_ENV_FALLBACK))
            .ok()?;
        let dir = PathBuf::from(home).join(HOME_TRANSCRIPTS_DIR);
        dir.is_dir().then_some(dir)
    }
}

impl UsageReader for ClaudeUsageReader {
    fn run_agents(
        &self,
        workspace_root: &Path,
        run_id: &str,
        run_started_at: Option<&str>,
    ) -> Option<Vec<AgentUsage>> {
        let dir = self.resolve_dir()?;
        Some(scan_run_agents_since(
            &dir,
            workspace_root,
            run_id,
            run_started_at,
        ))
    }

    fn agent_tokens(&self, session_id: &str, agent_id: &str) -> anyhow::Result<TokenUsage> {
        let dir = self
            .resolve_dir()
            .ok_or_else(|| anyhow::anyhow!("cannot determine the transcripts directory"))?;
        extract_from_agent_jsonl(&find_agent_jsonl(&dir, session_id, agent_id)?)
    }
}

#[cfg(test)]
#[path = "../tests/unit/claude_usage_tests.rs"]
mod tests;
