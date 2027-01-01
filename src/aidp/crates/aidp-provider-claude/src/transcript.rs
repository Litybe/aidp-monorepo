//! Reading a Claude Code transcript: bounded lines, side lines and message parts.

use std::io::{BufRead, Read};

use serde::Deserialize;
use serde_json::Value;

use crate::models::enums::content_part_type::ContentPartType;
use crate::models::transcript_part::TranscriptPart;

/// The lines of `reader`, lossily decoded; `None` for a line longer than `cap` bytes, skipped.
pub(crate) fn lines<R: BufRead>(mut reader: R, cap: u64) -> impl Iterator<Item = Option<String>> {
    let mut raw = Vec::new();
    std::iter::from_fn(move || {
        raw.clear();
        let read = reader.by_ref().take(cap).read_until(b'\n', &mut raw).ok()?;
        if read == 0 {
            return None;
        }
        if raw.last() != Some(&b'\n') && read as u64 >= cap {
            reader.skip_until(b'\n').ok()?;
            return Some(None);
        }
        Some(Some(String::from_utf8_lossy(&raw).into_owned()))
    })
}

/// True for a sub-agent line or one the harness wrote, neither of them the user's conversation.
pub(crate) fn is_aside(line: &Value) -> bool {
    line["isSidechain"] == true || line["isMeta"] == true
}

/// The text of a part when it deserializes as a text part; anything else is skipped.
pub(crate) fn text_part(part: &Value) -> Option<String> {
    let parsed = TranscriptPart::deserialize(part).ok()?;
    match parsed.kind {
        ContentPartType::Text => parsed.text,
        ContentPartType::Other => None,
    }
}
