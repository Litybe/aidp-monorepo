//! Reads a Claude Code transcript into a journal, and renders that journal as a note.

use crate::error::Result;
use crate::models::constants::paths::MARKDOWN_EXT;
use crate::models::constants::sessions::{
    COMMIT_PATTERN, EDIT_TOOLS, HARNESS_MESSAGE_PREFIX, JOURNAL_HEADING_CHARS, JOURNAL_MAX_COMMITS,
    JOURNAL_MAX_FILES, JOURNAL_MAX_PROMPTS, JOURNAL_PROMPT_CHARS, JOURNAL_REPLY_CHARS,
    JOURNAL_SESSION_CHARS, PIPELINE_PROMPT_PREFIX, SHELL_TOOLS, TRANSCRIPT_HEAD_BYTES,
};
use crate::models::enums::transcript_content::TranscriptContent;
use crate::models::session_journal::SessionJournal;
use crate::models::transcript_block::TranscriptBlock;
use crate::models::transcript_cursor::TranscriptCursor;
use crate::models::transcript_line::TranscriptLine;
use crate::text::short_hash;
use aidp_util::text::ellipsize_trimmed;
use regex::Regex;
use serde::Deserialize;
use serde_json::Value;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

const TYPE_USER: &str = "user";
const TYPE_ASSISTANT: &str = "assistant";
const TYPE_TEXT: &str = "text";
const TYPE_TOOL_USE: &str = "tool_use";
const LINE_MARKERS: [&str; 2] = ["\"type\":\"user\"", "\"type\":\"assistant\""];
const ELLIPSIS: &str = "...";
const MONTH_CHARS: usize = 7;
const DAY_CHARS: usize = 10;

static COMMIT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(COMMIT_PATTERN).expect("commit pattern"));

impl SessionJournal {
    /// True for a session of the user that asked for or changed something lasting.
    pub fn worth_keeping(&self) -> bool {
        let from_pipeline = self
            .prompts
            .first()
            .is_some_and(|prompt| prompt.starts_with(PIPELINE_PROMPT_PREFIX));
        !from_pipeline
            && self.started.is_some()
            && (self.prompt_count >= 2 || !self.files.is_empty() || !self.commits.is_empty())
    }

    /// `YYYY-MM/YYYY-MM-DD-<session>.md`, stable for the whole session.
    pub fn relative_path(&self) -> PathBuf {
        let started = self.started.as_deref().unwrap_or_default();
        let month: String = started.chars().take(MONTH_CHARS).collect();
        let day: String = started.chars().take(DAY_CHARS).collect();
        let session: String = self
            .session_id
            .chars()
            .take(JOURNAL_SESSION_CHARS)
            .collect();
        Path::new(&month).join(format!("{day}-{session}.{MARKDOWN_EXT}"))
    }

    /// The Markdown note of the session.
    pub fn render(&self, project: &str) -> String {
        let mut note = format!(
            "---\nsession: {}\nproject: {project}\nbranch: {}\nstarted: {}\nended: {}\nprompts: {}\n---\n\n# Session {}\n",
            self.session_id,
            self.branch.as_deref().unwrap_or_default(),
            self.started.as_deref().unwrap_or_default(),
            self.ended.as_deref().unwrap_or_default(),
            self.prompt_count,
            ellipsize_trimmed(
                self.prompts.first().map_or("", String::as_str),
                JOURNAL_HEADING_CHARS,
                ELLIPSIS,
            )
                .replace('\n', " "),
        );
        push_section(&mut note, "Demandes", &self.prompts);
        push_section(&mut note, "Fichiers modifies", &self.files);
        push_section(&mut note, "Commits", &self.commits);
        if let Some(reply) = &self.last_reply {
            note.push_str(&format!("\n## Fin de session\n\n{reply}\n"));
        }
        note
    }
}

fn push_section(note: &mut String, heading: &str, items: &[String]) {
    if items.is_empty() {
        return;
    }
    note.push_str(&format!("\n## {heading}\n\n"));
    for item in items {
        note.push_str(&format!("- {}\n", item.replace('\n', " ")));
    }
}

/// Builds the journal of a transcript; unreadable lines are skipped.
pub fn read_transcript(path: &Path) -> Result<SessionJournal> {
    Ok(read_transcript_from(path, None)?.journal)
}

/// Continues a previous read: only the lines appended since are parsed.
///
/// A truncated or replaced transcript, or no cursor, reads the whole file again.
pub fn read_transcript_from(
    path: &Path,
    previous: Option<TranscriptCursor>,
) -> Result<TranscriptCursor> {
    let mut file = std::fs::File::open(path)?;
    let length = file.metadata()?.len();
    let mut cursor = previous
        .filter(|cursor| {
            cursor.offset <= length && cursor.head == head_hash(&mut file, cursor.offset)
        })
        .unwrap_or_default();
    file.seek(SeekFrom::Start(cursor.offset))?;
    let mut reader = BufReader::new(file);
    let mut raw = Vec::new();
    loop {
        raw.clear();
        if reader.read_until(b'\n', &mut raw)? == 0 {
            break;
        }
        let complete = raw.ends_with(b"\n");
        let Ok(line) = std::str::from_utf8(&raw) else {
            if !complete {
                break;
            }
            cursor.offset += raw.len() as u64;
            continue;
        };
        let line = line.trim_end_matches(['\n', '\r']);
        if !complete || LINE_MARKERS.iter().any(|marker| line.contains(marker)) {
            let applied = read_line(line, &mut cursor.journal);
            if !complete && !applied {
                break;
            }
        }
        cursor.offset += raw.len() as u64;
    }
    cursor.head = head_hash(reader.get_mut(), cursor.offset);
    Ok(cursor)
}

fn head_hash(file: &mut std::fs::File, offset: u64) -> String {
    let wanted = offset.min(TRANSCRIPT_HEAD_BYTES as u64);
    let mut head = Vec::new();
    let read = file
        .seek(SeekFrom::Start(0))
        .and_then(|_| file.take(wanted).read_to_end(&mut head));
    match read {
        Ok(_) => short_hash(&String::from_utf8_lossy(&head)),
        Err(_) => String::new(),
    }
}

/// True when the line is complete JSON, whatever it adds to the journal.
fn read_line(line: &str, journal: &mut SessionJournal) -> bool {
    let Ok(entry) = serde_json::from_str::<Value>(line) else {
        return false;
    };
    if !LINE_MARKERS.iter().any(|marker| line.contains(marker)) {
        return true;
    }
    let Ok(entry) = TranscriptLine::deserialize(entry) else {
        return true;
    };
    if entry.is_sidechain == Some(true) || entry.is_meta == Some(true) {
        return true;
    }
    match entry.kind.as_deref() {
        Some(TYPE_USER) => read_user(&entry, journal),
        Some(TYPE_ASSISTANT) => read_assistant(&entry, journal),
        _ => {}
    }
    true
}

fn stamp(entry: &TranscriptLine, journal: &mut SessionJournal) {
    if journal.session_id.is_empty() {
        if let Some(session) = &entry.session_id {
            journal.session_id = session.clone();
        }
    }
    if let Some(branch) = entry.git_branch.as_deref().filter(|name| !name.is_empty()) {
        journal.branch = Some(branch.to_string());
    }
    if let Some(time) = &entry.timestamp {
        if journal.started.is_none() {
            journal.started = Some(time.clone());
        }
        journal.ended = Some(time.clone());
    }
}

/// The blocks that read as objects; any other entry of the array is skipped.
fn readable(blocks: &[Value]) -> impl Iterator<Item = TranscriptBlock> + '_ {
    blocks
        .iter()
        .filter_map(|block| TranscriptBlock::deserialize(block).ok())
}

fn prompt_text(content: &TranscriptContent) -> Option<String> {
    let text = match content {
        TranscriptContent::Text(text) => text.clone(),
        TranscriptContent::Blocks(blocks) => readable(blocks)
            .filter(|block| block.kind.as_deref() == Some(TYPE_TEXT))
            .filter_map(|block| block.text)
            .collect::<Vec<_>>()
            .join("\n"),
    };
    let trimmed = text.trim();
    (!trimmed.is_empty() && !trimmed.starts_with(HARNESS_MESSAGE_PREFIX))
        .then(|| trimmed.to_string())
}

fn read_user(entry: &TranscriptLine, journal: &mut SessionJournal) {
    let Some(text) = entry.message.content.as_ref().and_then(prompt_text) else {
        return;
    };
    stamp(entry, journal);
    journal.prompt_count += 1;
    if journal.prompts.len() < JOURNAL_MAX_PROMPTS {
        journal
            .prompts
            .push(ellipsize_trimmed(&text, JOURNAL_PROMPT_CHARS, ELLIPSIS));
    }
}

fn read_assistant(entry: &TranscriptLine, journal: &mut SessionJournal) {
    let Some(TranscriptContent::Blocks(blocks)) = &entry.message.content else {
        return;
    };
    stamp(entry, journal);
    for block in readable(blocks) {
        match block.kind.as_deref() {
            Some(TYPE_TEXT) => {
                if let Some(text) = block.text.filter(|text| !text.trim().is_empty()) {
                    journal.last_reply = Some(ellipsize_trimmed(
                        text.trim(),
                        JOURNAL_REPLY_CHARS,
                        ELLIPSIS,
                    ));
                }
            }
            Some(TYPE_TOOL_USE) => read_tool(&block, journal),
            _ => {}
        }
    }
}

fn read_tool(block: &TranscriptBlock, journal: &mut SessionJournal) {
    let name = block.name.as_deref().unwrap_or_default();
    if EDIT_TOOLS.contains(&name) {
        let file = block
            .input
            .file_path
            .as_deref()
            .or(block.input.notebook_path.as_deref());
        if let Some(file) = file {
            push_unique(&mut journal.files, file, JOURNAL_MAX_FILES);
        }
    } else if SHELL_TOOLS.contains(&name) {
        if let Some(subject) = block.input.command.as_deref().and_then(commit_subject) {
            push_unique(&mut journal.commits, &subject, JOURNAL_MAX_COMMITS);
        }
    }
}

fn commit_subject(command: &str) -> Option<String> {
    let captures = COMMIT.captures(command)?;
    (1..=3)
        .find_map(|group| captures.get(group))
        .map(|subject| subject.as_str().trim().to_string())
}

fn push_unique(list: &mut Vec<String>, item: &str, limit: usize) {
    if list.len() < limit && !list.iter().any(|known| known == item) {
        list.push(item.to_string());
    }
}

#[cfg(test)]
#[path = "../tests/unit/session_journal_tests.rs"]
mod tests;
