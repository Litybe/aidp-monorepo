use aidp_agents::PermissionMode;
use std::path::Path;

/// What one delegated task asks of its provider.
pub struct DelegationRequest<'a> {
    pub provider: &'a str,
    pub tier: &'a str,
    pub permission_mode: PermissionMode,
    pub persona: Option<&'a str>,
    pub work_dir: &'a Path,
}
