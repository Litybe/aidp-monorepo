use super::enums::control_method::ControlMethod;
use serde_json::Value;

/// One call to the daemon: method, path, query pairs and an optional JSON body.
#[derive(Debug, Clone, PartialEq)]
pub struct ControlRequest {
    pub method: ControlMethod,
    pub path: String,
    pub query: Vec<(&'static str, String)>,
    pub body: Option<Value>,
}
