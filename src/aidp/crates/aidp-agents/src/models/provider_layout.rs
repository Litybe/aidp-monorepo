/// Where a provider keeps its per-user files, each path relative to the user home directory.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProviderLayout {
    pub agents_dir: Option<String>,
    pub commands_dir: Option<String>,
    pub skills_dir: Option<String>,
    pub settings_file: Option<String>,
    pub transcripts_dir: Option<String>,
    pub transcripts_env: Option<String>,
}
