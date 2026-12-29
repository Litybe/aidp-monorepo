use serde::Serialize;

/// Whether an agent can use a server, as far as files and environment tell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum AgentMcpState {
    Active,
    ToFix,
}
