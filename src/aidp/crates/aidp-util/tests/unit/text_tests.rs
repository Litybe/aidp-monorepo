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

const YAML: &str = "dispatcher:\n  paused: true\n";

fn utf16(text: &str, little: bool) -> Vec<u8> {
    let mut bytes = if little {
        UTF16_LE_BOM.to_vec()
    } else {
        UTF16_BE_BOM.to_vec()
    };
    for unit in text.encode_utf16() {
        let pair = if little {
            unit.to_le_bytes()
        } else {
            unit.to_be_bytes()
        };
        bytes.extend_from_slice(&pair);
    }
    bytes
}

#[test]
fn plain_utf8_is_unchanged() {
    assert_eq!(decode_text(YAML.as_bytes()).unwrap(), YAML);
}

#[test]
fn a_utf8_bom_is_dropped() {
    let mut bytes = UTF8_BOM.to_vec();
    bytes.extend_from_slice(YAML.as_bytes());
    assert_eq!(decode_text(&bytes).unwrap(), YAML);
}

#[test]
fn utf16_with_a_bom_is_decoded_in_both_byte_orders() {
    let text = format!("{YAML}note: caf\u{e9} \u{1f600}\r\n");
    assert_eq!(decode_text(&utf16(&text, true)).unwrap(), text);
    assert_eq!(decode_text(&utf16(&text, false)).unwrap(), text);
}

#[test]
fn bytes_that_are_no_text_are_refused() {
    assert!(decode_text(&[0x66, 0xFF, 0x6F]).is_err());
    assert!(decode_text(&[0xFF, 0xFE, 0x41]).is_err());
    assert!(decode_text(&[0xFF, 0xFE, 0x00, 0xD8]).is_err());
}

#[test]
fn a_file_is_read_through_the_decoder() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("config.yaml");
    std::fs::write(&file, utf16(YAML, true)).unwrap();
    assert_eq!(read_text_file(&file).unwrap(), YAML);
    std::fs::write(&file, [0xFF, 0x00]).unwrap();
    let error = read_text_file(&file).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::InvalidData);
}

#[test]
fn lenient_read_drops_the_bom_of_a_powershell_file() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("x.json");
    std::fs::write(&file, b"\xEF\xBB\xBF{\"a\":1}").unwrap();
    assert_eq!(read_text_file(&file).unwrap(), "{\"a\":1}");
}

#[test]
fn bom_is_stripped_only_at_the_start() {
    assert_eq!(strip_bom("\u{FEFF}{}"), "{}");
    assert_eq!(strip_bom("{}"), "{}");
    assert_eq!(strip_bom("a\u{FEFF}"), "a\u{FEFF}");
}

#[test]
fn a_mark_follows_a_cut_text_only() {
    assert_eq!(ellipsize("éàü", 3, "..."), "éàü");
    assert_eq!(ellipsize("éàü", 2, "..."), "éà...");
    assert_eq!(ellipsize("ab cd", 3, "…"), "ab …");
    assert_eq!(ellipsize_trimmed("ab cd", 3, "…"), "ab…");
    assert_eq!(ellipsize_trimmed("ab ", 3, "…"), "ab ");
}

#[test]
fn a_comma_list_drops_spaces_and_empty_parts() {
    let parts: Vec<&str> = comma_list(" a, ,B b ,,é\r\n").collect();
    assert_eq!(parts, ["a", "B b", "é"]);
    assert_eq!(comma_list("").count(), 0);
    assert_eq!(comma_list(" , ").count(), 0);
}

#[test]
fn an_upsert_changes_top_level_fields_and_keeps_every_other_byte() {
    let note = "\u{feff}---\r\nmeta:\r\n  status: keep\r\nstatus : old\r\n---\r\nbody\nend";
    assert_eq!(
        upsert_frontmatter(note, &[("status", "new"), ("by", "me")]).as_deref(),
        Some("\u{feff}---\r\nmeta:\r\n  status: keep\r\nstatus: new\r\nby: me\r\n---\r\nbody\nend")
    );
    assert_eq!(
        upsert_frontmatter("---\n---", &[("a", "1")]).as_deref(),
        Some("---\na: 1\n---")
    );
    assert_eq!(upsert_frontmatter("body", &[("a", "1")]), None);
}

#[test]
fn the_first_line_skips_blank_ones_and_is_cut_in_characters() {
    assert_eq!(
        super::first_line("\r\n  \n  é1é2 \r\nnext", "none", 3),
        "é1é"
    );
    assert_eq!(super::first_line(" \n\t\n", "none", 200), "none");
    assert_eq!(super::first_line("", "nothing", 3), "not");
}
