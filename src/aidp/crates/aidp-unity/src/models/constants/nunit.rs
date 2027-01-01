//! Names of the NUnit3 result file.

pub const TEST_CASE_PATTERN: &str = r"<test-case\b([^>]*)>";
pub const ATTRIBUTE_PATTERN: &str = r#"([A-Za-z_:][\w:.-]*)\s*=\s*"([^"]*)""#;
pub const ATTRIBUTE_FULL_NAME: &str = "fullname";
pub const ATTRIBUTE_NAME: &str = "name";
pub const ATTRIBUTE_RESULT: &str = "result";
pub const TEST_CASE_END: &str = "</test-case>";
pub const SELF_CLOSING_TAG_END: &str = "/>";
pub const FAILURE_START: &str = "<failure>";
pub const MESSAGE_START: &str = "<message>";
pub const MESSAGE_END: &str = "</message>";
pub const CDATA_START: &str = "<![CDATA[";
pub const CDATA_END: &str = "]]>";
pub const ENTITY_START: char = '&';
pub const ENTITY_END: char = ';';
pub const ENTITY_MAX_LENGTH: usize = 10;
