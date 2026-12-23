//! Cuts counted in characters, so they never split one, and the frontmatter of a Markdown text.

const BYTE_ORDER_MARK: char = '\u{feff}';
const FRONTMATTER_FENCE: &str = "---";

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

/// The YAML and the body of a Markdown text that opens with a `---` block; `None` when it does not
/// open with one or never closes it. A byte order mark and Windows line ends are accepted.
pub fn split_frontmatter(text: &str) -> Option<(&str, &str)> {
    let text = text.strip_prefix(BYTE_ORDER_MARK).unwrap_or(text);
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

#[cfg(test)]
#[path = "../tests/unit/text_tests.rs"]
mod tests;
