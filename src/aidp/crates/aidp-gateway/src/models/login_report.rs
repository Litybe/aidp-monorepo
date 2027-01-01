use serde::Serialize;

/// The login block of `GET /api/diagnostics`; `detail` is `null` when there is nothing to show.
#[derive(Serialize)]
pub struct LoginReport {
    #[serde(rename = "checkedAt")]
    pub checked_at: String,
    pub detail: Option<String>,
    pub source: &'static str,
    pub state: &'static str,
}
