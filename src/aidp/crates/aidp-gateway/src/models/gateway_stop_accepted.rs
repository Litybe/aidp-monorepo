use serde::Serialize;

/// Body of the `202` answer of `POST /api/gateway/shutdown`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GatewayStopAccepted {
    pub stopping: bool,
    pub already_stopping: bool,
}
