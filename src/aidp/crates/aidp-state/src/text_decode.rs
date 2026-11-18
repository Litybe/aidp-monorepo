//! Decoding of hand-edited text files: editors and PowerShell write a UTF-8 byte-order mark, and
//! PowerShell 5 `Out-File` writes UTF-16 with one. Pure functions, the same on every OS.

use crate::models::constants::text_decode::{
    INVALID_UTF8_MESSAGE, ODD_UTF16_MESSAGE, UTF16_BE_BOM, UTF16_LE_BOM, UTF8_BOM,
};
use std::path::Path;

/// The text of `bytes`: a UTF-8 BOM is dropped, UTF-16 (either endianness, BOM required) is decoded,
/// anything else must be valid UTF-8.
pub fn decode_text(bytes: &[u8]) -> Result<String, String> {
    if let Some(rest) = bytes.strip_prefix(&UTF8_BOM) {
        return decode_utf8(rest);
    }
    if let Some(rest) = bytes.strip_prefix(&UTF16_LE_BOM) {
        return decode_utf16(rest, u16::from_le_bytes);
    }
    if let Some(rest) = bytes.strip_prefix(&UTF16_BE_BOM) {
        return decode_utf16(rest, u16::from_be_bytes);
    }
    decode_utf8(bytes)
}

fn decode_utf8(bytes: &[u8]) -> Result<String, String> {
    std::str::from_utf8(bytes)
        .map(str::to_string)
        .map_err(|_| INVALID_UTF8_MESSAGE.to_string())
}

fn decode_utf16(bytes: &[u8], unit: fn([u8; 2]) -> u16) -> Result<String, String> {
    if !bytes.len().is_multiple_of(2) {
        return Err(ODD_UTF16_MESSAGE.to_string());
    }
    let units: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|pair| unit([pair[0], pair[1]]))
        .collect();
    String::from_utf16(&units).map_err(|_| INVALID_UTF8_MESSAGE.to_string())
}

/// [`decode_text`] on a file; a decoding failure is an `InvalidData` error.
pub fn read_text_file(path: &Path) -> std::io::Result<String> {
    let bytes = std::fs::read(path)?;
    decode_text(&bytes)
        .map_err(|message| std::io::Error::new(std::io::ErrorKind::InvalidData, message))
}

#[cfg(test)]
#[path = "../tests/unit/text_decode_tests.rs"]
mod tests;
