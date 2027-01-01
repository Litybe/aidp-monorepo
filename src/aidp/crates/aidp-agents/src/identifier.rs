//! The identifier shape accepted for provider session ids and model names.

use crate::models::constants::identifier::MAX_LENGTH;

/// `^[A-Za-z0-9][A-Za-z0-9._-]{0,63}$`, without a regex crate.
pub fn is_safe_identifier(value: &str) -> bool {
    aidp_util::identifier::is_safe_identifier(value, MAX_LENGTH)
}

#[cfg(test)]
#[path = "../tests/unit/identifier_tests.rs"]
mod tests;
