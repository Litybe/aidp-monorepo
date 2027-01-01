//! Names, codes and messages of the provider settings routes.

use aidp_core::models::enums::model_tier::ModelTier;

/// Second path segment of the routes, after `settings`.
pub const SEGMENT_PROVIDERS: &str = super::http_api::PROVIDERS_SEGMENT;
/// Last segment of the routing preview route.
pub const SEGMENT_ROUTE_PREVIEW: &str = "route-preview";
/// Last segment of the cooldown route.
pub const SEGMENT_COOLDOWN: &str = "cooldown";
/// Last segment of the voice setup route.
pub const SEGMENT_VOICE_SETUP: &str = "voice-setup";
/// Value of the `section` field of the `settings.changed` event.
pub const SECTION_PROVIDERS: &str = "providers";
/// Model tiers a provider can map, in display order.
pub const TIERS: [&str; 4] = [
    ModelTier::Low.as_str(),
    ModelTier::Medium.as_str(),
    ModelTier::High.as_str(),
    ModelTier::Fabulous.as_str(),
];
/// Uppercase fragments that make an environment variable name a secret.
pub const SECRET_NAME_MARKERS: [&str; 7] =
    ["TOKEN", "KEY", "SECRET", "PASS", "AUTH", "CRED", "COOKIE"];
/// Whole `_`-separated words of an environment variable name that make it a secret (`PATH` is not).
pub const SECRET_NAME_WORDS: [&str; 1] = ["PAT"];
/// Suffix of the copy of the config file kept before a rewrite.
pub const BACKUP_SUFFIX: &str = ".bak";
/// Role of a preview that names none.
pub const DEFAULT_PREVIEW_ROLE: &str =
    aidp_core::models::enums::agent_role::AgentRole::Executor.as_str();
/// Wire code of a secret value sent from a non-loopback peer.
pub const CODE_SECRET_FROM_REMOTE: &str = "secret_from_remote";
/// Wire code of an execution field changed from a non-loopback peer.
pub const CODE_EXECUTION_FROM_REMOTE: &str = "execution_from_remote";
/// What a masked value or argument shows in a view sent to a non-loopback peer.
pub const MASK: &str = "…";
pub const MESSAGE_INVALID_SETTINGS: &str = "invalid provider settings";
pub const MESSAGE_SECRET_FROM_REMOTE: &str =
    "secret values are accepted from a loopback peer only; send keep: true to keep the stored one";
pub const MESSAGE_EXECUTION_FROM_REMOTE: &str =
    "what a provider runs and with which environment is changed from the daemon PC only";
pub const MESSAGE_NO_HOME: &str = "no home directory to hold config.json";
pub const MESSAGE_BAD_SHAPE: &str = "the body is not a provider settings document";
pub const MESSAGE_NO_STORED_SECRET: &str = "no stored value to keep";
pub const MESSAGE_VALUE_AND_KEEP: &str = "give either value or keep, not both";
pub const MESSAGE_NO_VALUE: &str = "give a value or keep: true";
pub const MESSAGE_BLANK: &str = "must not be blank";
pub const MESSAGE_DUPLICATE_ID: &str = "duplicate provider id";
pub const MESSAGE_RESERVED_ID: &str = "reserved id";
pub const MESSAGE_RUNNER_REQUIRED: &str = "a runner is required";
pub const MESSAGE_CLAUDE_RUNNER: &str = "the claude entry runs on claude";
pub const MESSAGE_BAD_ENV_NAME: &str = "not a valid environment variable name";
pub const MESSAGE_DUPLICATE_ENV: &str = "duplicate variable";
pub const MESSAGE_UNENFORCED_RULES: &str = "must be refuse or allow";
pub const MESSAGE_COOLDOWN: &str = "must be 0 or more";
pub const MESSAGE_BAD_CONDITION: &str = "unknown or malformed condition";
/// Provider ids a session can be started on; any other entry serves the flows only.
pub const SESSION_PICKABLE: [&str; 3] = ["claude", "agy", "hermes"];
