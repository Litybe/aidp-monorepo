use super::*;

#[test]
fn names_are_read_in_order_and_an_unclosed_brace_is_text() {
    assert_eq!(names("{a}-{b}{a}"), ["a", "b", "a"]);
    assert_eq!(names("} {a} {open"), ["a"]);
    assert_eq!(next("x={key};"), Some(("x=", "key", ";")));
    assert!(next("no braces").is_none());
    assert_eq!(names(&wrap("key")), ["key"]);
}
