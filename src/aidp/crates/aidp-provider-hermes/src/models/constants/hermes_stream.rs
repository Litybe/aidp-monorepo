//! Values of the events `hermes chat --format stream-json` writes and of those derived from them.
//! Checked against Hermes Agent 0.23.5.

pub const INIT_SUBTYPE: &str = "init";
/// Prefix of the tool call id: the rank of the call in the turn (the CLI gives no id).
pub const TOOL_ID_PREFIX: &str = "tool-";
