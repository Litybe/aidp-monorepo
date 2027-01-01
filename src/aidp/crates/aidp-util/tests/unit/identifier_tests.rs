use super::*;

const MAX_LEN: usize = 4;

#[test]
fn a_safe_identifier_starts_with_a_letter_or_digit_and_fits_the_limit() {
    for ok in ["a", "9.-_", "ab.."] {
        assert!(is_safe_identifier(ok, MAX_LEN), "{ok}");
    }
    for bad in ["", ".", "..", "-a", "_a", "a b", "a/b", "a:b", "é", "abcde"] {
        assert!(!is_safe_identifier(bad, MAX_LEN), "{bad}");
    }
}

#[test]
fn a_path_segment_is_neither_a_dot_entry_nor_a_path() {
    for ok in ["a", "...", ".hidden", "a b", "a:b"] {
        assert!(is_path_segment(ok), "{ok}");
    }
    for bad in ["", ".", "..", "a/b", "a\\b", "../x"] {
        assert!(!is_path_segment(bad), "{bad}");
    }
}
