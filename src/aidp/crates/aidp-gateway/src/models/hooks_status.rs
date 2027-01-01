use serde::Serialize;

/// The Claude Code hooks of the daemon.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HooksStatus {
    pub webhooks_enabled: bool,
    pub hooks_installed: bool,
}
