use serde::Serialize;

/// What `archive` reports.
#[derive(Serialize)]
pub(crate) struct ArchiveReply {
    pub archived: usize,
}
