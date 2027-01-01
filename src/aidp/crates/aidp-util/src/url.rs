//! Percent-encoding and decoding. When decoding, `+` is a space in a query, a plain `+` in a path.

const PERCENT: u8 = b'%';
const PLUS: u8 = b'+';
const SPACE: u8 = b' ';
const HEX_RADIX: u32 = 16;
const ESCAPE_LEN: usize = 3;

/// Percent-encodes `text` for one URL path segment.
pub fn encode_segment(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                out.push(byte as char)
            }
            other => out.push_str(&format!("%{other:02X}")),
        }
    }
    out
}

/// The byte the `%XX` escape at `index` stands for, read as raw bytes and never by slicing the text.
fn escaped_byte(bytes: &[u8], index: usize) -> Option<u8> {
    let digit = |offset: usize| char::from(*bytes.get(index + offset)?).to_digit(HEX_RADIX);
    u8::try_from(digit(1)? * HEX_RADIX + digit(2)?).ok()
}

/// The decoded bytes, and whether every `%` started a valid escape.
fn decode_bytes(text: &str, plus: u8) -> (Vec<u8>, bool) {
    let bytes = text.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut valid = true;
    let mut index = 0;
    while let Some(&byte) = bytes.get(index) {
        if byte == PERCENT {
            if let Some(escaped) = escaped_byte(bytes, index) {
                decoded.push(escaped);
                index += ESCAPE_LEN;
                continue;
            }
            valid = false;
        }
        decoded.push(if byte == PLUS { plus } else { byte });
        index += 1;
    }
    (decoded, valid)
}

/// A path segment, decoded; a malformed escape stays as written.
pub fn decode_path(segment: &str) -> String {
    String::from_utf8_lossy(&decode_bytes(segment, PLUS).0).into_owned()
}

/// [`decode_path`], refusing a malformed escape or invalid UTF-8: for paths that open files.
pub fn decode_path_strict(segment: &str) -> Option<String> {
    let (bytes, valid) = decode_bytes(segment, PLUS);
    valid.then(|| String::from_utf8(bytes).ok()).flatten()
}

/// A query key or value, decoded; a malformed escape stays as written.
pub fn decode_query(text: &str) -> String {
    String::from_utf8_lossy(&decode_bytes(text, SPACE).0).into_owned()
}

#[cfg(test)]
#[path = "../tests/unit/url_tests.rs"]
mod tests;
