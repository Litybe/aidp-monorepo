//! Reads run usage from Claude Code transcripts: where they live and how their JSONL is shaped.

use crate::claude_paths::project_slug;
use crate::models::agent_meta::AgentMeta;
use crate::models::claude_usage_reader::ClaudeUsageReader;
use crate::models::constants::claude_usage::*;
use crate::models::constants::claude_workspace::TRANSCRIPT_EXT;
use crate::models::enums::claude_error::ClaudeError;
use crate::models::usage_accumulator::UsageAccumulator;
use crate::models::usage_line::UsageLine;
use aidp_core::tokens::{AgentUsage, TokenUsage};
use aidp_core::usage_reader::UsageReader;
use aidp_util::paths::same_path;
use regex::Regex;
use std::io::BufRead;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// A transcript's token usage, summed by [`UsageAccumulator`].
pub fn extract_from_agent_jsonl(jsonl_path: &Path) -> Result<TokenUsage, ClaudeError> {
    let file = std::fs::File::open(jsonl_path).map_err(|error| ClaudeError::Open {
        path: jsonl_path.to_path_buf(),
        error,
    })?;
    let reader = std::io::BufReader::new(file);

    let mut usage = UsageAccumulator::default();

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
        usage.insert(idx, msg.id, u);
    }

    Ok(usage.total())
}

pub fn find_agent_jsonl(
    claude_projects_dir: &Path,
    session_id: &str,
    agent_id: &str,
) -> Result<std::path::PathBuf, ClaudeError> {
    for entry in std::fs::read_dir(claude_projects_dir).map_err(|error| ClaudeError::ReadDir {
        path: claude_projects_dir.to_path_buf(),
        error,
    })? {
        let entry = entry?;
        let subagent_dir = entry.path().join(session_id).join(SUBAGENTS_DIR);

        let flat = subagent_dir.join(format!("{AGENT_FILE_PREFIX}{agent_id}.{TRANSCRIPT_EXT}"));
        if flat.exists() {
            return Ok(flat);
        }

        let workflows_dir = subagent_dir.join(WORKFLOWS_DIR);
        if let Ok(wf_entries) = std::fs::read_dir(&workflows_dir) {
            for wf in wf_entries.flatten() {
                let candidate = wf
                    .path()
                    .join(format!("{AGENT_FILE_PREFIX}{agent_id}.{TRANSCRIPT_EXT}"));
                if candidate.exists() {
                    return Ok(candidate);
                }
            }
        }
    }
    Err(ClaudeError::AgentTranscriptNotFound {
        session_id: session_id.to_string(),
        agent_id: agent_id.to_string(),
        projects_dir: claude_projects_dir.to_path_buf(),
    })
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
) -> Result<Option<AgentUsage>, ClaudeError> {
    let file = std::fs::File::open(path).map_err(|error| ClaudeError::Open {
        path: path.to_path_buf(),
        error,
    })?;
    let reader = std::io::BufReader::new(file);

    let mut usage = UsageAccumulator::default();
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
        let Ok(parsed) = serde_json::from_str::<UsageLine>(&line) else {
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
                usage.insert(idx, msg.id, u);
            }
        }
    }

    let Some(run_id) = run_id else {
        return Ok(None);
    };
    if run_id != expected_run_id {
        return Ok(None);
    }

    let agent_type =
        std::fs::read_to_string(path.with_extension("").with_extension(META_EXTENSION))
            .ok()
            .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
            .and_then(|meta| crate::claude_stream::read::<AgentMeta>(&meta).agent_type);

    Ok(Some(AgentUsage {
        agent_id: agent_id.to_string(),
        wf_run_id: Some(run_id),
        session_id,
        stage,
        task_id,
        model,
        agent_type,
        usage: usage.total(),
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
    let encoded = project_slug(&workspace_root.to_string_lossy());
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
                    if p.extension().is_some_and(|e| e == TRANSCRIPT_EXT)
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
                            if p.extension().is_some_and(|e| e == TRANSCRIPT_EXT)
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
                    Err(error) => {
                        tracing::warn!(path = %jsonl.display(), %error, "transcript not counted");
                    }
                }
            }
        }
    }

    out
}

fn confirm_cwd(jsonl_path: &Path, workspace_root: &str) -> bool {
    use std::io::Read;
    let mut prefix = Vec::new();
    let read = std::fs::File::open(jsonl_path)
        .and_then(|file| file.take(CWD_PREFIX_BYTES).read_to_end(&mut prefix));
    if let Err(error) = read {
        tracing::warn!(path = %jsonl_path.display(), %error, "transcript not counted");
        return false;
    }
    let prefix = String::from_utf8_lossy(&prefix);
    let Some(cwd) = extract_cwd(&prefix) else {
        return false;
    };
    same_path(&cwd, workspace_root)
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

    /// The configured directory, else where Claude Code keeps transcripts, which must exist.
    fn resolve_dir(&self) -> Option<PathBuf> {
        if let Some(dir) = &self.projects_dir {
            return Some(dir.clone());
        }
        crate::claude_paths::projects_dir().filter(|dir| dir.is_dir())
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
        let dir = self.resolve_dir().ok_or(ClaudeError::NoTranscriptsDir)?;
        let transcript = find_agent_jsonl(&dir, session_id, agent_id)?;
        Ok(extract_from_agent_jsonl(&transcript)?)
    }
}

#[cfg(test)]
#[path = "../tests/unit/claude_usage_tests.rs"]
mod tests;
