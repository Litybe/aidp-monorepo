//! Option groups shared by several verbs, flattened into each of them.
//! The structs carry no doc comment: clap would take it as the verb's help.

use clap::Args;
use std::path::PathBuf;

#[derive(Args, Debug)]
pub struct DaemonUrl {
    /// Daemon URL; defaults to `AIDP_GATEWAY_URL` or the local daemon.
    #[arg(long)]
    pub url: Option<String>,
}

#[derive(Args, Debug)]
pub struct ProjectDir {
    /// Unity project root.
    #[arg(long, value_name = "PATH")]
    pub project: PathBuf,
}

#[derive(Args, Debug)]
pub struct RepoArg {
    /// Repository as `owner/name`; defaults to the current repository.
    #[arg(long)]
    pub repo: Option<String>,
}

#[derive(Args, Debug)]
pub struct StateDirArgs {
    /// State directory of the daemon (default: $AIDP_GATEWAY_DIR or ~/.aidp/gateway).
    #[arg(long)]
    pub state_dir: Option<PathBuf>,
    /// Go on when the filesystem cannot lock files, so a running daemon cannot be detected.
    #[arg(long)]
    pub force: bool,
}

#[derive(Args, Debug)]
pub struct PatchArgs {
    /// fileID of the block to edit (with --property and --value).
    #[arg(long, value_name = "ID", requires_all = ["property", "value"])]
    pub file_id: Option<String>,
    /// Field name, for example m_Name or m_LocalPosition.x.
    #[arg(long, value_name = "FIELD")]
    pub property: Option<String>,
    /// New value.
    #[arg(long, value_name = "VALUE", allow_hyphen_values = true)]
    pub value: Option<String>,
    /// JSON array of {file_id, property_path, value}, instead of the three flags above.
    #[arg(long, value_name = "JSON", conflicts_with = "file_id")]
    pub patches_json: Option<String>,
    /// Print the diff without writing the file.
    #[arg(long)]
    pub dry_run: bool,
}
