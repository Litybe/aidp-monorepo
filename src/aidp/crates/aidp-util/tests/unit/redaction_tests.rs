use super::mask;

#[test]
fn every_occurrence_is_masked_and_an_empty_secret_masks_nothing() {
    assert_eq!(mask("a key b key", "key"), "a <redacted> b <redacted>");
    assert_eq!(mask("abc", ""), "abc");
}
