use super::*;

const LONG_IDENTIFIER_LENGTH: usize = 65;

#[test]
fn accepts_alphanumeric_names_with_dots_underscores_and_dashes() {
    assert!(is_safe_identifier("claude-3.5_sonnet"));
    assert!(is_safe_identifier("0b7c2e6a-1d2f-4c7e-9a2b-3c4d5e6f7a8b"));
}

#[test]
fn rejects_empty_leading_symbol_metacharacters_and_overlong_names() {
    assert!(!is_safe_identifier(""));
    assert!(!is_safe_identifier("-x"));
    assert!(!is_safe_identifier("x\" & calc"));
    assert!(!is_safe_identifier(&"a".repeat(LONG_IDENTIFIER_LENGTH)));
}
