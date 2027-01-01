//! Names of `GET /api/sessions/launch-defaults`, the defaults of a new session.

use aidp_agents::models::enums::permission_mode::PermissionMode;

pub const NOTE_GEMINI: &str = "validation manuelle non supportée";
pub const GEMINI_MODES: [PermissionMode; 3] = [
    PermissionMode::AcceptEdits,
    PermissionMode::Bypass,
    PermissionMode::Plan,
];
pub const AUTONOMOUS_MODES: [PermissionMode; 1] = [PermissionMode::Bypass];
