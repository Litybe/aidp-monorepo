use super::layout_path::LayoutPath;

/// Where a provider keeps its per-user files; the `String` paths are relative to the user home.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProviderLayout {
    pub agents_dir: Option<String>,
    pub commands_dir: Option<String>,
    pub skills_dir: Option<String>,
    pub settings_file: Option<String>,
    pub transcripts_dir: Option<String>,
    pub transcripts_env: Option<String>,
    /// The instructions file the CLI reads for every project.
    pub agents_file: Option<LayoutPath>,
    /// The file holding the user's MCP servers.
    pub mcp_config: Option<LayoutPath>,
    pub skill_roots: Vec<LayoutPath>,
}
