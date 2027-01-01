use super::lenient::lenient;
use serde::Deserialize;
use serde_json::Value;

/// One question of an agent, as far as its summary reads it.
#[derive(Deserialize, Default, Debug)]
pub struct AgentQuestion {
    #[serde(default, deserialize_with = "lenient")]
    pub question: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    pub options: Option<Vec<Value>>,
}
