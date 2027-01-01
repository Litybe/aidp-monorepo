pub use aidp_agents::models::constants::launch_policy::{
    HEADLESS_DENIAL_GUIDANCE, HEADLESS_DENIED_COMMANDS,
};
pub const INVALID_SCOPED_VAULT: &str = "instance AIDP_VAULT must be an absolute path or off";
/// Set in the environment of every headless session: `aidp` refuses there the verbs above, global options or not.
pub const HEADLESS_SESSION_ENV: &str = aidp_util::env::HEADLESS_SESSION_ENV;
pub const HEADLESS_SESSION_VALUE: &str = "1";
pub const HEADLESS_SESSION_REFUSAL: &str =
    "refused in a headless session: only the flow publishes, merges or launches sessions";
/// A launch request that sets an account or endpoint variable only a provider entry may set.
pub const RESERVED_ENV_REFUSAL: &str =
    "env sets a variable only a provider entry may set; name it in config.json providers";
/// Start of the refusal of a launch that depends on a providers or routing config the daemon could not read.
pub const PROVIDERS_REFUSED: &str =
    "config.json providers or routing cannot be read, so this launch is refused; fix the file or name a built-in provider";
/// Reason recorded for a provider the routing skipped because it refuses the launch.
pub const ROUTING_REFUSED: &str = "refuses this launch";
/// Refusal of a launch with images on a provider without the `images` capability.
pub const IMAGES_UNSUPPORTED: &str =
    "this provider takes text messages only: remove the image or pick another provider";
