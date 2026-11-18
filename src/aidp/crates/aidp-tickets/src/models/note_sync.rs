use crate::models::note_issue::NoteIssue;
use serde::Serialize;

/// What [`crate::note_sync::sync`] found: notes whose key the database lacks, notes whose key it
/// holds and that are not the note recorded at import (conflicts), and notes it cannot read.
#[derive(Debug, Default, Serialize)]
pub struct NoteSync {
    pub imported: Vec<String>,
    pub conflicts: Vec<NoteIssue>,
    pub unreadable: Vec<NoteIssue>,
}
