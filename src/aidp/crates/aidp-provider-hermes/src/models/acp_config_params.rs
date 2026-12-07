use serde::Serialize;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AcpConfigParams {
    pub session_id: String,
    pub config_id: &'static str,
    pub value: String,
}
