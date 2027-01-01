use aidp_gateway_base::models::enums::workspace_kind::WorkspaceKind;
use aidp_gateway_base::models::workspace_request::WorkspaceRequest;
use std::path::PathBuf;

/// Where a fix session runs and who owns the directory.
pub struct FixWorkspace {
    pub request: WorkspaceRequest,
    pub path: PathBuf,
    pub kind: WorkspaceKind,
    pub owned: bool,
}
