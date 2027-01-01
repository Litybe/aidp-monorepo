use crate::models::note_sync::NoteSync;
use serde::Serialize;

/// What `import` reports: whether the missing notes were inserted, and the comparison.
#[derive(Serialize)]
pub(crate) struct ImportNotesReply {
    pub applied: bool,
    pub notes: NoteSync,
}
