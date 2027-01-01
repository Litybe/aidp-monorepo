use aidp_memory::models::enums::source::Source;

/// What a background re-index works on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReindexKind {
    /// The files of the project; empty `sources` means every file source.
    Files { sources: Vec<Source>, full: bool },
    /// Only embeds the chunks that lack a vector, in every project.
    EmbedPending,
    /// Only indexes the ticket texts waiting in the state database.
    TicketText,
}
