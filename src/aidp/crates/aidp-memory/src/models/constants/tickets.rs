//! How ticket texts are stored in the index.

/// Folder part of the path of a ticket chunk; files indexed before the ticket database used other paths.
pub const TICKET_PATH_PREFIX: &str = "tickets/";
/// Extension of the path of a ticket chunk.
pub const TICKET_PATH_EXTENSION: &str = ".md";
/// `LIKE` pattern of the paths a ticket chunk has now.
pub const TICKET_PATH_PATTERN: &str = "tickets/%";
/// Separator between a ticket key and its summary in the indexed heading.
pub const TICKET_TITLE_SEPARATOR: &str = " - ";
