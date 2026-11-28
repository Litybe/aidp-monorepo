use serde_json::Value;

/// What a provider reports about its session when it starts or announces a change.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SessionInfo {
    pub session_id: Option<String>,
    pub model: Option<String>,
    pub permission_mode: Option<String>,
    pub tools: Value,
}
