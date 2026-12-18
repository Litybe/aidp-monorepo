use serde::Deserialize;

/// The arguments of every `aidp mcp control` tool; each tool reads the fields it declares.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct ControlArguments {
    pub id: Option<String>,
    pub limit: Option<usize>,
    pub status: Option<String>,
    pub state: Option<String>,
    pub when: Option<String>,
    pub cwd: Option<String>,
    pub prompt: Option<String>,
    pub provider: Option<String>,
    pub model: Option<String>,
    pub project: Option<String>,
    pub path: Option<String>,
    pub script: Option<String>,
    pub patches: Option<serde_json::Value>,
    pub dry_run: Option<bool>,
}
