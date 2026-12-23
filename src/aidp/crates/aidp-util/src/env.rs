//! Environment variables several crates agree on.

/// Root of the skill the binary reads its templates from.
pub const SKILL_ROOT_ENV: &str = "AIDP_SKILL_ROOT";
/// State directory of the daemon.
pub const GATEWAY_DIR_ENV: &str = "AIDP_GATEWAY_DIR";
/// The run a command works on when none is named.
pub const RUN_ENV: &str = "AIDP_RUN";
/// Set when nobody is there to approve a gate.
pub const AUTO_APPROVE_GATES_ENV: &str = "AIDP_AUTO_APPROVE_GATES";
/// The `aidp` executable a child must call.
pub const AIDP_BIN_ENV: &str = "AIDP_BIN";
/// Token of the HTTP API.
pub const ENV_UI_TOKEN: &str = "AIDP_UI_TOKEN";
/// Browser origins the HTTP API accepts.
pub const ENV_ALLOWED_ORIGINS: &str = "AIDP_ALLOWED_ORIGINS";
/// The `hermes` executable, when not the one on `PATH`.
pub const HERMES_BIN_ENV: &str = "AIDP_HERMES_BIN";
/// Hermes' own state directory.
pub const HERMES_HOME_ENV: &str = "HERMES_HOME";
