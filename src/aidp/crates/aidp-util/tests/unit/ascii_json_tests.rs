use super::*;
use serde_json::json;

#[test]
fn ascii_json_escapes_astral_characters_as_surrogate_pairs() {
    let text = to_ascii_json(&json!({ "emoji": "\u{1F600}" }));
    assert!(text.is_ascii());
    assert!(text.contains("\\ud83d\\ude00"));
}

#[test]
fn a_file_is_written_with_its_folder() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("inputs").join("a.json");
    write_ascii_json(&path, &json!({ "label": "é" })).unwrap();
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "{\n  \"label\": \"\\u00e9\"\n}"
    );
}
