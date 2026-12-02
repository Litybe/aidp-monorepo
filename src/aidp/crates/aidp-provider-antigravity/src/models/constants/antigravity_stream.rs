//! Values of the events `agy --output-format stream-json` writes and of those derived from them.

pub const SUCCESS_SUBTYPE: &str = "success";
pub const ERROR_SUBTYPE: &str = "error";
pub const MESSAGE_SEPARATOR: &str = ": ";
pub const INTERRUPTED_SUBTYPE: &str = "interrupted";
/// Prefix of the tool call id: the index of the step that ran the tool.
pub const TOOL_ID_PREFIX: &str = "step-";
pub const BYTE_ORDER_MARK: char = '\u{feff}';
