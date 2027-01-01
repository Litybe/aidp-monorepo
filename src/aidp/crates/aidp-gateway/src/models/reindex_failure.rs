use serde::Serialize;

/// Data of the event that says a re-index failed.
#[derive(Serialize)]
pub struct ReindexFailure<'a> {
    pub error: &'a str,
    pub ok: bool,
    pub project: &'a str,
    pub trigger: &'a str,
}
