//! Text made safe to use as one file or folder name.

/// `text` with every character that is neither an ASCII letter or digit, `-`, nor in `extra`
/// replaced by `_`.
pub fn file_safe(text: &str, extra: &str) -> String {
    text.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || extra.contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect()
}

#[cfg(test)]
#[path = "../tests/unit/file_names_tests.rs"]
mod tests;
