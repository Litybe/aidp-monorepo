use super::*;
use proptest::prelude::*;

#[test]
fn plus_is_a_space_only_in_a_query() {
    assert_eq!(decode_query("a+b%20c"), "a b c");
    assert_eq!(decode_path("a+b%20c"), "a+b c");
}

#[test]
fn a_malformed_escape_stays_or_is_refused() {
    for raw in ["%zz", "abc%", "%é", "%+5", "%4"] {
        assert_eq!(decode_path(raw), raw);
        assert_eq!(decode_path_strict(raw), None);
    }
    assert_eq!(decode_query("%41B"), "AB");
    assert_eq!(decode_path_strict("%C3%A9").as_deref(), Some("é"));
    assert_eq!(decode_path_strict("%FF"), None);
}

proptest! {
    #[test]
    fn decoding_never_panics(raw in "[%+0-9a-fA-F\u{e9}\u{c0}\u{6f22} \u{a0}]{0,32}") {
        let _ = (decode_query(&raw), decode_path_strict(&raw));
    }
}

#[test]
fn encode_segment_escapes_everything_but_unreserved() {
    assert_eq!(encode_segment("aidp:ready"), "aidp%3Aready");
    assert_eq!(encode_segment("good first issue"), "good%20first%20issue");
    assert_eq!(encode_segment("a-b_c.d~e"), "a-b_c.d~e");
}

#[test]
fn file_names_are_percent_encoded() {
    assert_eq!(encode_segment("a b é.html"), "a%20b%20%C3%A9.html");
}
