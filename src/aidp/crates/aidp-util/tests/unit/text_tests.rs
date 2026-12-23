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

#[test]
fn a_frontmatter_is_split_with_a_mark_and_either_line_end() {
    assert_eq!(
        split_frontmatter("---\na: 1\n---\nbody\n"),
        Some(("a: 1\n", "body\n"))
    );
    assert_eq!(
        split_frontmatter("\u{feff}---\r\na: 1\r\n--- \r\nbody"),
        Some(("a: 1\r\n", "body"))
    );
    assert_eq!(split_frontmatter("---\n---"), Some(("", "")));
}

#[test]
fn an_unclosed_or_absent_frontmatter_is_refused() {
    for text in [
        "",
        "body",
        "---\na: 1\n",
        "----\na: 1\n---\n",
        "---\na: 1\n---x\n",
    ] {
        assert_eq!(split_frontmatter(text), None, "{text:?}");
    }
}
