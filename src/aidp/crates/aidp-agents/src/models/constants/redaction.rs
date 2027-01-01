//! What replaces a secret value, and which values count as secrets.

/// Shortest value masked: shorter ones are flags (`true`, `1`), not credentials.
pub const MIN_SECRET_CHARS: usize = 8;
/// Keys of a provider protocol message whose values identify it: a raw message keeps them.
pub const CONTROL_FIELDS: &[&str] = &[
    "type",
    "subtype",
    "session_id",
    "model",
    "permissionMode",
    "id",
    "name",
    "request_id",
    "tool_name",
    "tool_use_id",
    "role",
    "tools",
];
/// Keys of a protocol message masked whole, control names included.
pub const PAYLOAD_FIELDS: &[&str] = &["input", "output", "questions"];
