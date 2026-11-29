pub use aidp_agents::models::constants::launch_policy::{
    HEADLESS_DENIAL_GUIDANCE, HEADLESS_DENIED_COMMANDS,
};
pub const INVALID_SCOPED_VAULT: &str = "instance AIDP_VAULT must be an absolute path or off";
/// Set in the environment of every headless session: `aidp` refuses there the verbs above, global options or not.
pub const HEADLESS_SESSION_ENV: &str = "AIDP_HEADLESS_SESSION";
pub const HEADLESS_SESSION_VALUE: &str = "1";
pub const HEADLESS_SESSION_REFUSAL: &str =
    "refused in a headless session: only the flow publishes, merges or launches sessions";
/// A launch request that sets an account or endpoint variable only a provider entry may set.
pub const RESERVED_ENV_REFUSAL: &str =
    "env sets a variable only a provider entry may set; name it in config.json providers";
