use serde::Serialize;

/// The report of a tick or a plan that could not open the ticket store.
#[derive(Serialize)]
pub struct DispatchErrorReport {
    pub error: String,
}
