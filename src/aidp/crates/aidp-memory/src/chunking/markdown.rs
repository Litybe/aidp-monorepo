//! Markdown chunker: one section per heading, long sections cut with a light overlap.

use super::pack_lines;
use crate::models::constants::markdown::TITLE_JOINER;
use crate::models::enums::chunk_kind::ChunkKind;
use crate::models::raw_chunk::RawChunk;
use aidp_util::text::CODE_FENCE;

const FRONTMATTER_MAX_LINES: usize = 200;
const CODE_FENCES: [&str; 2] = [CODE_FENCE, "~~~"];
const MAX_HEADING_LEVEL: usize = 6;

/// Cuts a Markdown or plain text file; `fallback_title` names text before the first heading.
pub fn chunk_markdown(text: &str, fallback_title: &str) -> Vec<RawChunk> {
    let lines: Vec<&str> = text.lines().collect();
    let first_line = frontmatter_end(text);
    let mut chunks: Vec<RawChunk> = Vec::new();
    let mut headings: Vec<(usize, String)> = Vec::new();
    let mut section: Vec<(usize, &str)> = Vec::new();
    let mut title = fallback_title.to_string();
    let mut in_fence = false;
    for (index, line) in lines.iter().enumerate().skip(first_line) {
        let heading = if fenced(line, &mut in_fence) {
            None
        } else {
            parse_heading(line)
        };
        if let Some((level, name)) = heading {
            flush_section(&section, &title, &mut chunks);
            section.clear();
            while headings.last().is_some_and(|(open, _)| *open >= level) {
                headings.pop();
            }
            headings.push((level, name));
            title = headings
                .iter()
                .map(|(_, name)| name.as_str())
                .collect::<Vec<_>>()
                .join(TITLE_JOINER);
        }
        section.push((index + 1, line));
    }
    flush_section(&section, &title, &mut chunks);
    chunks
}

/// The text of the first level-one heading of a body, outside code fences.
pub fn title_of_note(body: &str) -> Option<String> {
    let mut in_fence = false;
    for line in body.lines() {
        if fenced(line, &mut in_fence) {
            continue;
        }
        if let Some((1, name)) = parse_heading(line) {
            return Some(name);
        }
    }
    None
}

/// Opens or closes a code block on a fence line; true while the line is inside one.
fn fenced(line: &str, in_fence: &mut bool) -> bool {
    let trimmed = line.trim_start();
    if CODE_FENCES.iter().any(|fence| trimmed.starts_with(fence)) {
        *in_fence = !*in_fence;
    }
    *in_fence
}

/// Lines of the opening frontmatter; `0` past [`FRONTMATTER_MAX_LINES`], where `---` is a mere rule.
fn frontmatter_end(text: &str) -> usize {
    aidp_util::text::split_frontmatter(text)
        .map(|(yaml, _)| yaml.lines().count() + 2)
        .filter(|&lines| lines <= FRONTMATTER_MAX_LINES + 1)
        .unwrap_or(0)
}

fn parse_heading(line: &str) -> Option<(usize, String)> {
    let level = line
        .chars()
        .take_while(|&character| character == '#')
        .count();
    if level == 0 || level > MAX_HEADING_LEVEL {
        return None;
    }
    let rest = &line[level..];
    if !rest.starts_with(char::is_whitespace) {
        return None;
    }
    let name = rest.trim().trim_end_matches('#').trim();
    if name.is_empty() {
        None
    } else {
        Some((level, name.to_string()))
    }
}

fn flush_section(section: &[(usize, &str)], title: &str, chunks: &mut Vec<RawChunk>) {
    let memory = &aidp_core::settings::current().memory;
    for piece in pack_lines(
        section,
        memory.markdown_max_chars(),
        memory.markdown_overlap_chars(),
    ) {
        let heading_only = piece
            .text
            .lines()
            .filter(|line| !line.trim().is_empty())
            .all(|line| line.starts_with('#'));
        if heading_only {
            continue;
        }
        chunks.push(RawChunk::from_piece(piece, title, ChunkKind::Section, None));
    }
}

#[cfg(test)]
#[path = "../../tests/unit/markdown_tests.rs"]
mod tests;
