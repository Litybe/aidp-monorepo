use serde::{Deserialize, Serialize};

aidp_util::string_enum! {
    /// `scope.mode` of a stage: where its sub-agent may write.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub enum ScopeMode {
        StageDirOnly = "stage_dir_only",
        Production = "production",
        Tests = "tests",
        RepoWide = "repo_wide",
        Custom = "custom",
    }
}
