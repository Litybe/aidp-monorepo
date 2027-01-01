//! Names safe to pass as one program argument or one path segment.

/// An ASCII letter or digit, `.`, `_` or `-`.
pub fn is_identifier_character(character: char) -> bool {
    character.is_ascii_alphanumeric() || matches!(character, '.' | '_' | '-')
}

/// Identifier characters only, at most `max_len` of them, the first one a letter or a digit.
pub fn is_safe_identifier(value: &str, max_len: usize) -> bool {
    value.len() <= max_len
        && value.starts_with(|first: char| first.is_ascii_alphanumeric())
        && value.chars().all(is_identifier_character)
}

/// Not empty, not `.` or `..`, and no path separator.
pub fn is_path_segment(value: &str) -> bool {
    !matches!(value, "" | "." | "..") && !value.contains(['/', '\\'])
}

#[cfg(test)]
#[path = "../tests/unit/identifier_tests.rs"]
mod tests;
