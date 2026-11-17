/// Environment variable overriding the gateway state directory.
pub const GATEWAY_DIR_ENV: &str = "AIDP_GATEWAY_DIR";
/// Home-relative parent of the default state directory.
pub const HOME_AIDP_DIR: &str = ".aidp";
/// Default state directory name under the home-relative parent.
pub const GATEWAY_DIR_NAME: &str = "gateway";
/// Database file name inside the state directory.
pub const DB_FILE: &str = "state.db";
/// Error text when neither the variable nor a home directory resolves.
pub const UNRESOLVED_STATE_DIR: &str = "cannot resolve the gateway state directory: set AIDP_GATEWAY_DIR or a home directory (USERPROFILE / HOME)";
