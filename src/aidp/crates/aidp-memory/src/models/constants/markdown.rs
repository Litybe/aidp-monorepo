//! Markdown pieces the notes, the chunks and the indexed tickets share.

/// Start of the heading line that holds the title.
pub const TITLE_PREFIX: &str = "# ";
/// Prefix of a section heading.
pub const SECTION_PREFIX: &str = "## ";
/// Separator of the titles of nested headings in a chunk title.
pub const TITLE_JOINER: &str = " > ";
