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
/// Role of a preview that names none.
pub const DEFAULT_PREVIEW_ROLE: &str =
    aidp_core::models::enums::agent_role::AgentRole::Executor.as_str();
/// Wire code of a secret value sent from a non-loopback peer.
pub const CODE_SECRET_FROM_REMOTE: &str = "secret_from_remote";
/// Wire code of an execution field changed from a non-loopback peer.
pub const CODE_EXECUTION_FROM_REMOTE: &str = "execution_from_remote";
/// What a masked value or argument shows in a view sent to a non-loopback peer.
pub const MASK: &str = "…";
pub const MESSAGE_BLANK: &str = "must not be blank";
pub const MESSAGE_BAD_ENV_NAME: &str = "not a valid environment variable name";
pub const MESSAGE_DUPLICATE_ENV: &str = "duplicate variable";
/// Provider ids a session can be started on; any other entry serves the flows only.
pub const SESSION_PICKABLE: [&str; 3] = ["claude", "agy", "hermes"];
