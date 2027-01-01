use serde::Deserialize;

/// The `content` block of a message or thought chunk.
#[derive(Debug, Default, Deserialize)]
pub struct AcpText {
    #[serde(default, deserialize_with = "crate::lenient::field")]
    pub text: Option<String>,
}
