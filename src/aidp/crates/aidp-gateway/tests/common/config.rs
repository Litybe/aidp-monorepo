//! The daemon configuration every gateway test starts from.

use aidp_gateway::http::HttpConfig;
use std::path::PathBuf;

/// The writable configuration of a test daemon; a test changes a field with `..config(..)`.
pub fn config(state_dir: PathBuf, vault_root: PathBuf) -> HttpConfig {
    HttpConfig {
        state_dir,
        vault_root,
        hook_token: "hook-secret".to_string(),
        ui_token: "ui-secret".to_string(),
        read_only: false,
        allowed_origins: vec![],
    }
}
