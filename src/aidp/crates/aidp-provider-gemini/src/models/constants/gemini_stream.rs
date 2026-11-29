//! Values of the events `gemini --output-format stream-json` writes and of those derived from them.

pub const SUCCESS_SUBTYPE: &str = "success";
pub const ERROR_SUBTYPE: &str = "error";
pub const LOG_PREFIX: &str = "gemini";
pub const MESSAGE_SEPARATOR: &str = ": ";
pub const INTERRUPTED_SUBTYPE: &str = "interrupted";
