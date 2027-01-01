use super::*;

/// A valid escape is left alone.
#[test]
fn valid_escapes_are_kept() {
    let text = r#"{"a":"x\ny\\z"}"#;
    assert_eq!(escape_stray_backslashes(text), text);
}

#[test]
fn whole_text_then_fenced_block_and_never_a_bare_object_in_prose() {
    assert_eq!(parse_json_reply("  {\"a\":1}\n").unwrap()["a"], 1);
    let fenced = "done\n```json\n{\"p\":\"C:\\Users\"}\n```\nbye";
    assert_eq!(parse_json_reply(fenced).unwrap()["p"], r"C:\Users");
    assert!(parse_json_reply("done {\"a\":1} bye").is_err());
}
