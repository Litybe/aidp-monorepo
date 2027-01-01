use super::*;

#[test]
fn words_are_joined_and_the_cut_never_ends_on_a_separator() {
    assert_eq!(slug("  a_b -- c ", usize::MAX), "a-b-c");
    assert_eq!(slug("abc def", 4), "abc");
    assert_eq!(slug("é!", usize::MAX), "");
}
