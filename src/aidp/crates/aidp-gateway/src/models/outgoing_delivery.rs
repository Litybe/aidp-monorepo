use serde_json::Value;

/// One automation delivery waiting to be posted by the delivery worker.
pub struct OutgoingDelivery {
    pub automation_id: String,
    pub name: String,
    pub url: String,
    pub body: Value,
}
