//! Names of the NUnit3 result file.

pub const TEST_CASE_PATTERN: &str = r"<test-case\b([^>]*)>";
pub const ATTRIBUTE_PATTERN: &str = r#"([A-Za-z_:][\w:.-]*)\s*=\s*"([^"]*)""#;
pub const ATTRIBUTE_FULL_NAME: &str = "fullname";
pub const ATTRIBUTE_NAME: &str = "name";
pub const ATTRIBUTE_RESULT: &str = "result";
pub const RESULT_PASSED: &str = "Passed";
pub const RESULT_FAILED: &str = "Failed";
pub const RESULT_SKIPPED: &str = "Skipped";
pub const ENTITY_START: char = '&';
pub const ENTITY_END: char = ';';
pub const ENTITY_NUMERIC_PREFIX: char = '#';
pub const ENTITY_HEX_PREFIX: [char; 2] = ['x', 'X'];
pub const ENTITY_LT: &str = "lt";
pub const ENTITY_GT: &str = "gt";
pub const ENTITY_AMP: &str = "amp";
pub const ENTITY_QUOT: &str = "quot";
pub const ENTITY_APOS: &str = "apos";
pub const ENTITY_MAX_LENGTH: usize = 10;
pub const HEX_RADIX: u32 = 16;
pub const DECIMAL_RADIX: u32 = 10;
