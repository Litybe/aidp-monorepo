use aidp_tickets::dispatcher_state::DispatcherState;
use serde::Serialize;

/// The body of `GET /api/dispatcher`: the state, plus why a broken configuration pauses it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DispatcherStateReport {
    #[serde(flatten)]
    pub state: DispatcherState,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub config_error: Option<String>,
}
