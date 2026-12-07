use serde::Serialize;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AcpOutcome {
    pub outcome: &'static str,
    pub option_id: String,
}
