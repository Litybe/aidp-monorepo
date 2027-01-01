use crate::models::attention_signal::AttentionSignal;

/// The signals computed for one pull request of the viewer, before they are stored.
#[derive(Debug, Clone)]
pub struct PrSignals {
    pub repo: String,
    pub number: u64,
    pub head_sha: String,
    /// No seen mark and no own comment.
    pub unseen: bool,
    pub signals: Vec<AttentionSignal>,
}
