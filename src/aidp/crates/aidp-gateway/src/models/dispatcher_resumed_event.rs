use serde::Serialize;

/// Bus payload of `dispatcher.resumed`.
#[derive(Serialize)]
pub struct DispatcherResumedEvent {
    pub reason: &'static str,
}
