use serde::Serialize;

/// Bus payload of `usage.quotas_updated`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QuotasUpdatedEvent {
    pub updated_at: String,
    pub providers: usize,
    pub applied: bool,
}
