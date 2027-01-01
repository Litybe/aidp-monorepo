//! SHA-256 and lowercase hexadecimal, the spelling every digest of the program uses.

use std::fmt::Write as _;

use sha2::{Digest, Sha256};

/// `bytes` as lowercase hexadecimal, two characters per byte.
pub fn hex(bytes: &[u8]) -> String {
    let mut spelled = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(spelled, "{byte:02x}");
    }
    spelled
}

/// Lowercase hexadecimal SHA-256 of `bytes`.
pub fn sha256_hex(bytes: impl AsRef<[u8]>) -> String {
    hex(&Sha256::digest(bytes.as_ref()))
}

#[cfg(test)]
#[path = "../tests/unit/hash_tests.rs"]
mod tests;
