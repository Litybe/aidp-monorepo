use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct AcpTextBlock {
    pub r#type: &'static str,
    pub text: String,
}
