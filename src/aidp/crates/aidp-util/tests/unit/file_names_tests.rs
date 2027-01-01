use super::file_safe;

#[test]
fn only_letters_digits_dashes_and_the_extra_characters_are_kept() {
    assert_eq!(file_safe("a-1_b.c/é", ""), "a-1_b_c__");
    assert_eq!(file_safe("a-1_b.c/é", "_."), "a-1_b.c__");
}
