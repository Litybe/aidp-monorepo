//! Byte-order marks recognised at the start of a hand-edited text file.

pub const UTF8_BOM: [u8; 3] = [0xEF, 0xBB, 0xBF];
pub const UTF16_LE_BOM: [u8; 2] = [0xFF, 0xFE];
pub const UTF16_BE_BOM: [u8; 2] = [0xFE, 0xFF];
pub const INVALID_UTF8_MESSAGE: &str = "the file is not valid UTF-8 or UTF-16 text";
pub const ODD_UTF16_MESSAGE: &str = "the UTF-16 file has an odd number of bytes";
