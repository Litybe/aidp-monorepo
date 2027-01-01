//! Cuts counted in characters, comma lists, the byte order mark, reading and editing Markdown
//! frontmatter, and the decoding of hand-edited files (UTF-8 with or without a mark, UTF-16).

use std::path::Path;

/// The byte order mark Windows PowerShell 5.1 puts before the text it writes.
pub const BYTE_ORDER_MARK: char = '\u{feff}';
/// Line that opens and closes a Markdown frontmatter.
pub const FRONTMATTER_FENCE: &str = "---";
/// Fence of a Markdown code block.
pub const CODE_FENCE: &str = "```";
/// Fence of a code block that itself holds [`CODE_FENCE`].
pub const LONG_CODE_FENCE: &str = "````";
pub const THOUSAND: u64 = 1_000;
pub const MILLION: u64 = 1_000_000;
/// Turns a ratio into a percentage.
pub const PERCENT: f64 = 100.0;
const UTF8_BOM: [u8; 3] = [0xEF, 0xBB, 0xBF];
const UTF16_LE_BOM: [u8; 2] = [0xFF, 0xFE];
const UTF16_BE_BOM: [u8; 2] = [0xFE, 0xFF];
const INVALID_UTF8_MESSAGE: &str = "the file is not valid UTF-8 or UTF-16 text";
const ODD_UTF16_MESSAGE: &str = "the UTF-16 file has an odd number of bytes";

/// The ASCII spelling of a lowercase accented letter or ligature, `None` for any other character.
pub fn fold_accent(character: char) -> Option<&'static str> {
    Some(match character {
        'à' | 'â' | 'ä' | 'á' | 'ã' | 'å' => "a",
        'ç' => "c",
        'è' | 'é' | 'ê' | 'ë' => "e",
        'ì' | 'í' | 'î' | 'ï' => "i",
        'ñ' => "n",
        'ò' | 'ó' | 'ô' | 'ö' | 'õ' => "o",
        'ù' | 'ú' | 'û' | 'ü' => "u",
        'ý' | 'ÿ' => "y",
        'œ' => "oe",
        'æ' => "ae",
        _ => return None,
    })
}

/// The first `count` characters of `text`.
pub fn head(text: &str, count: usize) -> &str {
    text.char_indices()
        .nth(count)
        .map_or(text, |(index, _)| &text[..index])
}

/// The last `count` characters of `text`.
pub fn tail(text: &str, count: usize) -> &str {
    let Some(skipped) = count.checked_sub(1) else {
        return "";
    };
    text.char_indices()
        .rev()
        .nth(skipped)
        .map_or(text, |(index, _)| &text[index..])
}

/// `text` without one leading byte order mark.
pub fn strip_bom(text: &str) -> &str {
    text.strip_prefix(BYTE_ORDER_MARK).unwrap_or(text)
}

/// The first `max_chars` characters of `text` then `mark`; `text` whole when it is not longer.
pub fn ellipsize(text: &str, max_chars: usize, mark: &str) -> String {
    let kept = head(text, max_chars);
    if kept.len() == text.len() {
        return text.to_string();
    }
    format!("{kept}{mark}")
}

/// [`ellipsize`] that drops the white space the cut leaves before the mark.
pub fn ellipsize_trimmed(text: &str, max_chars: usize, mark: &str) -> String {
    let kept = head(text, max_chars);
    if kept.len() == text.len() {
        return text.to_string();
    }
    format!("{}{mark}", kept.trim_end())
}

/// The first non-blank line of `text`, trimmed and cut to `max_chars`; `empty` when it has none.
pub fn first_line(text: &str, empty: &str, max_chars: usize) -> String {
    let line = text.lines().map(str::trim).find(|line| !line.is_empty());
    head(line.unwrap_or(empty), max_chars).to_string()
}

/// The parts of a comma-separated list, trimmed, without the empty ones.
pub fn comma_list(text: &str) -> impl Iterator<Item = &str> {
    text.split(',')
        .map(str::trim)
        .filter(|part| !part.is_empty())
}

/// The YAML and the body of a Markdown text that opens with a `---` block; `None` when it does not
/// open with one or never closes it. A byte order mark and Windows line ends are accepted.
pub fn split_frontmatter(text: &str) -> Option<(&str, &str)> {
    let text = strip_bom(text);
    let mut lines = text.split_inclusive('\n');
    let opening = lines.next()?;
    if opening.trim_end() != FRONTMATTER_FENCE {
        return None;
    }
    let start = opening.len();
    let mut end = start;
    for line in lines {
        if line.trim_end() == FRONTMATTER_FENCE {
            return Some((&text[start..end], &text[end + line.len()..]));
        }
        end += line.len();
    }
    None
}

/// The text of `bytes`: a UTF-8 BOM is dropped, UTF-16 (either endianness, BOM required) is decoded,
/// anything else must be valid UTF-8.
pub fn decode_text(bytes: &[u8]) -> Result<String, String> {
    if let Some(rest) = bytes.strip_prefix(&UTF8_BOM) {
        return decode_utf8(rest);
    }
    if let Some(rest) = bytes.strip_prefix(&UTF16_LE_BOM) {
        return decode_utf16(rest, u16::from_le_bytes);
    }
    if let Some(rest) = bytes.strip_prefix(&UTF16_BE_BOM) {
        return decode_utf16(rest, u16::from_be_bytes);
    }
    decode_utf8(bytes)
}

fn decode_utf8(bytes: &[u8]) -> Result<String, String> {
    std::str::from_utf8(bytes)
        .map(str::to_string)
        .map_err(|_| INVALID_UTF8_MESSAGE.to_string())
}

fn decode_utf16(bytes: &[u8], unit: fn([u8; 2]) -> u16) -> Result<String, String> {
    if !bytes.len().is_multiple_of(2) {
        return Err(ODD_UTF16_MESSAGE.to_string());
    }
    let units: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|pair| unit([pair[0], pair[1]]))
        .collect();
    String::from_utf16(&units).map_err(|_| INVALID_UTF8_MESSAGE.to_string())
}

/// [`decode_text`] on a file; a decoding failure is an `InvalidData` error.
pub fn read_text_file(path: impl AsRef<Path>) -> std::io::Result<String> {
    let bytes = std::fs::read(path)?;
    decode_text(&bytes)
        .map_err(|message| std::io::Error::new(std::io::ErrorKind::InvalidData, message))
}

/// Whether `line` assigns the top-level frontmatter field `key`.
pub fn is_frontmatter_key_line(line: &str, key: &str) -> bool {
    line.strip_prefix(key)
        .is_some_and(|rest| rest.trim_start().starts_with(':'))
}

/// `text` with each field set to its raw YAML value, added when absent, every other byte kept.
/// `None` without a closed frontmatter.
pub fn upsert_frontmatter(text: &str, fields: &[(&str, &str)]) -> Option<String> {
    let (yaml, _) = split_frontmatter(text)?;
    let start = text.find('\n')? + 1;
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut seen = vec![false; fields.len()];
    let mut updated = text[..start].to_string();
    for line in yaml.split_inclusive('\n') {
        match fields
            .iter()
            .position(|(key, _)| is_frontmatter_key_line(line, key))
        {
            Some(index) => {
                let (key, value) = fields[index];
                let ending = &line[line.trim_end_matches(['\r', '\n']).len()..];
                updated.push_str(&format!("{key}: {value}{ending}"));
                seen[index] = true;
            }
            None => updated.push_str(line),
        }
    }
    for ((key, value), _) in fields.iter().zip(seen).filter(|(_, seen)| !seen) {
        updated.push_str(&format!("{key}: {value}{newline}"));
    }
    updated.push_str(&text[start + yaml.len()..]);
    Some(updated)
}

#[cfg(test)]
#[path = "../tests/unit/text_tests.rs"]
mod tests;
