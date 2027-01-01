//! Markers of a unified diff hunk header, `@@ -old[,count] +new[,count] @@`.

pub const HUNK_PREFIX: &str = "@@ -";
pub const HUNK_END: &str = " @@";
pub const HUNK_RIGHT_SEPARATOR: &str = " +";
pub const HUNK_RANGE_SEPARATOR: char = ',';
pub const HUNK_NEW_RANGE_PREFIX: char = '+';
