use crate::models::enums::memory_kind::MemoryKind;

/// Folder of the notes with no route.
pub const NO_ROUTE_DIR: &str = "general";
/// Longest title excerpt in a note file name.
pub const SLUG_MAX_CHARS: usize = 48;
/// Separator of the type and the id in a note reference.
pub const NOTE_REF_SEPARATOR: char = ':';
/// Kind of a hand-written note that names none.
pub const NOTE_DEFAULT_KIND: MemoryKind = MemoryKind::Fact;
/// Id at the start of a note file name.
pub const NOTE_FILE_ID_PATTERN: &str = r"^M-(\d+)";
