use aidp_core::Format;

/// What a command hands back to `main` for printing.
pub enum Payload {
    Empty,
    Text(String),
    Json {
        value: serde_json::Value,
        format: Option<Format>,
    },
}
