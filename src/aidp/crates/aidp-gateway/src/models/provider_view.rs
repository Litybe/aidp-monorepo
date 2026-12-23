use std::collections::BTreeMap;

use aidp_agents::{ProviderRunner, UnenforcedRules, VoiceSupport};
use serde::Serialize;

use super::provider_env_from_view::ProviderEnvFromView;
use super::provider_env_view::ProviderEnvView;

/// One provider of the settings page: its entry, its probe and its availability for routing.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ProviderView {
    pub id: String,
    pub builtin: bool,
    pub runner: Option<ProviderRunner>,
    pub program: Option<String>,
    pub args: Vec<String>,
    pub models: BTreeMap<String, String>,
    pub env: Vec<ProviderEnvView>,
    pub env_from: Vec<ProviderEnvFromView>,
    pub unenforced_rules: UnenforcedRules,
    pub on_subscription: bool,
    pub found: bool,
    /// A session can be started on it: its id is in `SESSION_PICKABLE` and the CLI is found.
    pub session_pickable: bool,
    pub version: Option<String>,
    pub cooldown_until: Option<String>,
    pub unavailable_reason: Option<String>,
    /// The provider's native voice dictation; absent when it has none.
    pub voice: Option<VoiceSupport>,
}
