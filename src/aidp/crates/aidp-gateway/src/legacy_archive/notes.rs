//! Recognises the notes the old generators wrote, and nothing else.

use crate::models::constants::legacy_archive::*;
use crate::models::enums::NoteKind;
use aidp_core::models::constants::vault::NOTE_PREFIX;
use aidp_util::text::FRONTMATTER_FENCE;

/// The kind of generated note `text` is, when `file_name` in a folder named `parent_name`
/// `depth` levels under `Pipelines` is exactly where a generator put one.
pub fn recognise(file_name: &str, parent_name: &str, depth: usize, text: &str) -> Option<NoteKind> {
    let declared = declared_kind(text)?;
    let expected_name = |name: &str| file_name == format!("{NOTE_PREFIX}{name}{NOTE_SUFFIX}");
    let fits = match declared {
        NoteKind::Dashboard => depth == 0 && file_name == DASHBOARD_NOTE,
        NoteKind::Flow => depth == TICKET_DEPTH && file_name == FLOW_NOTE,
        NoteKind::Repo => depth == 1 && expected_name(parent_name),
        NoteKind::Feature => depth == TICKET_DEPTH && expected_name(parent_name),
        NoteKind::Run | NoteKind::Stage => depth >= RUN_DEPTH && expected_name(parent_name),
    };
    if !fits {
        return None;
    }
    let complete = match declared {
        NoteKind::Flow => is_flow_body(text),
        _ => ends_with_footer(text),
    };
    complete.then_some(declared)
}

fn declared_kind(text: &str) -> Option<NoteKind> {
    let mut lines = text.lines();
    if lines.next()?.trim_end() != FRONTMATTER_FENCE {
        return None;
    }
    let mut kind = None;
    for line in lines.take(FRONTMATTER_MAX_LINES) {
        let line = line.trim_end();
        if line == FRONTMATTER_FENCE {
            return kind;
        }
        if let Some(value) = line.strip_prefix("aidp: ") {
            kind = NoteKind::parse(value.trim());
        }
    }
    None
}

fn ends_with_footer(text: &str) -> bool {
    text.lines()
        .rev()
        .map(str::trim_end)
        .find(|line| !line.is_empty())
        == Some("*Note générée par `aidp` — toute édition manuelle sera écrasée au prochain run.*")
}

fn is_flow_body(text: &str) -> bool {
    let mut lines = text.lines().map(str::trim_end).skip(1);
    let mut tagged = false;
    for line in lines.by_ref().take(FRONTMATTER_MAX_LINES) {
        if line == FRONTMATTER_FENCE {
            break;
        }
        tagged |= line == "tags: [aidp/flow]";
    }
    tagged
        && lines
            .find(|line| !line.is_empty())
            .is_some_and(|line| line.starts_with(FLOW_NOTE_HEADING_PREFIX))
}

#[cfg(test)]
#[path = "../../tests/unit/legacy_archive_notes_tests.rs"]
mod tests;
