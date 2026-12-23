//! Cuts counted in characters, so they never split one.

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

#[cfg(test)]
#[path = "../tests/unit/text_tests.rs"]
mod tests;
