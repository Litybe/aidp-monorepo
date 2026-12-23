use super::*;

#[test]
fn cuts_count_characters_not_bytes() {
    assert_eq!(head("éàü", 2), "éà");
    assert_eq!(tail("éàü", 2), "àü");
}

#[test]
fn a_short_text_is_whole_and_zero_is_empty() {
    assert_eq!((head("ab", 5), tail("ab", 5)), ("ab", "ab"));
    assert_eq!((head("ab", 0), tail("ab", 0)), ("", ""));
}
