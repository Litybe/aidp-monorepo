use super::*;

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
