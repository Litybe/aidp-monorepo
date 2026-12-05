//! Values of the events `hermes chat --format stream-json` writes and of those derived from them.
//! Doc-derived, not yet verified against a real install.

pub const SUCCESS_SUBTYPE: &str = "success";
pub const ERROR_SUBTYPE: &str = "error";
pub const MESSAGE_SEPARATOR: &str = ": ";
pub const INTERRUPTED_SUBTYPE: &str = "interrupted";
pub const INIT_SUBTYPE: &str = "init";
/// Prefix of the tool call id: the rank of the call in the turn (the CLI gives no id).
pub const TOOL_ID_PREFIX: &str = "tool-";
pub const BYTE_ORDER_MARK: char = '\u{feff}';
