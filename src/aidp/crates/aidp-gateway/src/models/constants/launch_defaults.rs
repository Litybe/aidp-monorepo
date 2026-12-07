//! Names of `GET /api/sessions/launch-defaults`, the defaults of a new session.

pub const SEGMENT_LAUNCH_DEFAULTS: &str = "launch-defaults";
pub const QUERY_PROVIDER: &str = "provider";
pub const PROVIDERS_CONFIG_INVALID: &str = "providers config is invalid";
pub const MODE_DEFAULT: &str = "default";
pub const MODE_ACCEPT_EDITS: &str = "acceptEdits";
pub const MODE_BYPASS: &str = "bypass";
pub const MODE_BYPASS_CONFIGURED: &str = "bypassPermissions";
pub const MODE_PLAN: &str = "plan";
pub const MODE_AUTO: &str = "auto";
pub const MODE_DONT_ASK: &str = "dontAsk";
pub const ALL_MODES: [&str; 6] = [
    MODE_DEFAULT,
    MODE_ACCEPT_EDITS,
    MODE_BYPASS,
    MODE_PLAN,
    MODE_AUTO,
    MODE_DONT_ASK,
];
pub const GEMINI_MODES: [&str; 3] = [MODE_ACCEPT_EDITS, MODE_BYPASS, MODE_PLAN];
pub const AUTONOMOUS_MODES: [&str; 1] = [MODE_BYPASS];
pub const NOTE_ANTIGRAVITY: &str = "toujours autonome : validation manuelle non supportée";
pub const NOTE_HERMES: &str = "toujours autonome (--yolo) : validation manuelle non supportée";
pub const NOTE_GEMINI: &str = "validation manuelle non supportée";
