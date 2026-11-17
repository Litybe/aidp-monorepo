use serde::Serialize;

/// A legacy note the database cannot take as it is, with why.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NoteIssue {
    pub path: String,
    pub key: Option<String>,
    pub reason: String,
}
