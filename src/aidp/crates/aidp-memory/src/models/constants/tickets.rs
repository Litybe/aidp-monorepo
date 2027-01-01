//! How ticket texts are stored in the index.

/// Folder part of the path of a ticket chunk; files indexed before the ticket database used other paths.
pub const TICKET_PATH_PREFIX: &str = "tickets/";
/// Separator between a ticket key and its summary in the indexed heading.
pub const TICKET_TITLE_SEPARATOR: &str = " - ";
