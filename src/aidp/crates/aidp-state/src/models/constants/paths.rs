/// Database file name inside the state directory.
pub const DB_FILE: &str = "state.db";
/// Error text when neither the variable nor a home directory resolves.
pub const UNRESOLVED_STATE_DIR: &str = "cannot resolve the gateway state directory: set AIDP_GATEWAY_DIR or a home directory (USERPROFILE / HOME)";
/// Directory name holding cargo test binaries.
pub const TEST_BINARY_DIR: &str = "deps";
/// Error text when the default state database is refused.
pub const DEFAULT_STATE_FORBIDDEN: &str = "refusing to open the default state database in a test or guarded process: bind the vault to an isolated state directory (aidp_state::IsolatedState)";
/// Variable cargo sets in the environment of every test binary it runs.
pub const CARGO_MANIFEST_DIR_ENV: &str = "CARGO_MANIFEST_DIR";
/// Error text when an inherited `AIDP_GATEWAY_DIR` is refused in a test or guarded process.
pub const INHERITED_GATEWAY_DIR_FORBIDDEN: &str = "refusing the AIDP_GATEWAY_DIR inherited from the environment in a test or guarded process: it may be the developer's real state directory; set it (and AIDP_GATEWAY_DIR_ACK to the same value) from the test, or bind an isolated state directory";
