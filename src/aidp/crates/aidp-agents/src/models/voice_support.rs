use serde::Serialize;

/// The native voice dictation of a provider's CLI, as a client reaches it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct VoiceSupport {
    /// Name of the key that toggles dictation in the CLI, such as `F5`; the client turns it into terminal bytes.
    pub key: String,
    /// True while a one-time setup is still needed before the key works.
    pub setup_needed: bool,
}

/// What a provider's voice setup did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceSetupReport {
    /// The files written, one path each; empty when everything was already in place.
    pub changed: Vec<String>,
    /// True when a running CLI must be restarted to pick the change up.
    pub restart_required: bool,
}
