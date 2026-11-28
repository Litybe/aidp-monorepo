//! The identifier shape accepted for provider session ids and model names.

use crate::models::constants::identifier::{EXTRA_CHARACTERS, MAX_LENGTH};

/// `^[A-Za-z0-9][A-Za-z0-9._-]{0,63}$`, without a regex crate.
pub fn is_safe_identifier(value: &str) -> bool {
    let mut characters = value.chars();
    match characters.next() {
        Some(first) if first.is_ascii_alphanumeric() => {}
        _ => return false,
    }
    value.len() <= MAX_LENGTH
        && characters.all(|character| {
            character.is_ascii_alphanumeric() || EXTRA_CHARACTERS.contains(&character)
        })
}

#[cfg(test)]
#[path = "../tests/unit/identifier_tests.rs"]
mod tests;
