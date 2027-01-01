pub use aidp_agents::models::constants::launch_policy::{
    HEADLESS_DENIAL_GUIDANCE, HEADLESS_DENIED_COMMANDS,
};
/// Set in the environment of every headless session: `aidp` refuses there the verbs above, global options or not.
pub const HEADLESS_SESSION_ENV: &str = aidp_util::env::HEADLESS_SESSION_ENV;
pub const HEADLESS_SESSION_VALUE: &str = "1";
/// A launch request that sets an account or endpoint variable only a provider entry may set.
pub const RESERVED_ENV_REFUSAL: &str =
    "env sets a variable only a provider entry may set; name it in config.json providers";
/// Refusal of a launch with images on a provider without the `images` capability.
pub const IMAGES_UNSUPPORTED: &str =
    "this provider takes text messages only: remove the image or pick another provider";
