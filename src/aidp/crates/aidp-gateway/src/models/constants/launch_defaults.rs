//! Names of `GET /api/sessions/launch-defaults`, the defaults of a new session.

use aidp_agents::PermissionMode;

pub const SEGMENT_LAUNCH_DEFAULTS: &str = "launch-defaults";
pub const PROVIDERS_CONFIG_INVALID: &str = "providers config is invalid";
pub const NOTE_ANTIGRAVITY: &str = "toujours autonome : validation manuelle non supportée";
pub const NOTE_HERMES: &str = "toujours autonome (--yolo) : validation manuelle non supportée";
pub const NOTE_GEMINI: &str = "validation manuelle non supportée";
pub const ALL_MODES: [PermissionMode; 6] = [
    PermissionMode::Default,
    PermissionMode::AcceptEdits,
    PermissionMode::Bypass,
    PermissionMode::Plan,
    PermissionMode::Auto,
    PermissionMode::DontAsk,
];
pub const GEMINI_MODES: [PermissionMode; 3] = [
    PermissionMode::AcceptEdits,
    PermissionMode::Bypass,
    PermissionMode::Plan,
];
pub const AUTONOMOUS_MODES: [PermissionMode; 1] = [PermissionMode::Bypass];
