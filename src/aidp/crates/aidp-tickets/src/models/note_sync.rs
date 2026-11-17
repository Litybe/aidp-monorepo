use crate::models::note_issue::NoteIssue;
use serde::Serialize;

/// What [`crate::note_sync::sync`] found: notes absent from the database, notes edited since
/// their import, notes it cannot read, and tickets changed on both sides.
#[derive(Debug, Default, Serialize)]
pub struct NoteSync {
    pub imported: Vec<String>,
    pub refreshed: Vec<String>,
    pub conflicts: Vec<NoteIssue>,
    pub unreadable: Vec<NoteIssue>,
}
