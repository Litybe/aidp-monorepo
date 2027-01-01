use serde::Deserialize;

/// The `agent-<id>.meta.json` beside a sub-agent transcript.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct AgentMeta {
    #[serde(rename = "agentType")]
    #[serde(deserialize_with = "crate::claude_stream::lenient")]
    pub agent_type: Option<String>,
}
