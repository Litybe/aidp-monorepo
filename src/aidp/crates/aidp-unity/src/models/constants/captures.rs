//! Fields and kinds of the playtest captures listing.

pub const FIELD_ID: &str = "id";
pub const FIELD_PASSED: &str = "passed";
pub const FIELD_FILES: &str = "files";
pub const FIELD_PATH: &str = "path";
pub const FIELD_SIZE: &str = "size";
pub const FIELD_KIND: &str = "kind";
pub const KIND_PNG: &str = "png";
pub const KIND_GIF: &str = "gif";
pub const PATH_SEPARATOR: char = '/';
pub const ESCAPED_SEPARATOR: char = '\\';
pub const HIDDEN_PREFIX: char = '.';
pub const MAX_CAPTURE_DEPTH: usize = 8;
pub const MAX_CAPTURE_ENTRIES: usize = 2000;
