use serde::Serialize;

/// Bus payload of `dispatcher.waiting`.
#[derive(Serialize)]
pub struct DispatcherWaitingEvent<'a> {
    pub until: Option<&'a str>,
    pub window: Option<&'a str>,
    pub utilization: f64,
    pub limit: f64,
}
