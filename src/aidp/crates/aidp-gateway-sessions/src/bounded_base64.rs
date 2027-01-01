//! Decoding of the base64 files a client sends, refused above a size.

use base64::engine::general_purpose::STANDARD;
use base64::Engine;

/// Why a base64 payload was refused.
#[derive(Debug, thiserror::Error)]
pub(crate) enum Base64Refusal {
    #[error("dataBase64 is not valid base64")]
    Invalid,
    #[error("decoded data is too large")]
    TooLarge,
}

/// The bytes of `data`, at most `max` of them.
pub(crate) fn decode_base64_bounded(data: &str, max: usize) -> Result<Vec<u8>, Base64Refusal> {
    let bytes = STANDARD
        .decode(data.as_bytes())
        .map_err(|_| Base64Refusal::Invalid)?;
    if bytes.len() > max {
        return Err(Base64Refusal::TooLarge);
    }
    Ok(bytes)
}
