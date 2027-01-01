use serde::Serialize;

/// Data of the event that says a re-index ended well.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReindexReport<'a> {
    pub chunks: usize,
    pub duration_ms: u64,
    pub embedded: usize,
    pub indexed: usize,
    pub ok: bool,
    pub project: &'a str,
    pub removed: usize,
    pub trigger: &'a str,
    pub unchanged: usize,
    pub updated: usize,
}
