use aidp_integrations::pr::PrStatus;

/// The live facts a write is decided on, re-read from the PR status right before it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrWriteState {
    pub head_sha: String,
    pub head_ref: String,
    pub author: Option<String>,
    pub viewer: Option<String>,
}

impl PrWriteState {
    /// Reads the state out of a status; `None` when it carries no head sha.
    pub fn from_status(status: &PrStatus) -> Option<Self> {
        Some(PrWriteState {
            head_sha: status.head.sha.clone()?,
            head_ref: status.head.name.clone(),
            author: status.author.clone(),
            viewer: status.viewer.clone(),
        })
    }

    /// True when the viewer wrote the pull request.
    pub fn is_own_pr(&self) -> bool {
        matches!((&self.author, &self.viewer), (Some(author), Some(viewer)) if author.eq_ignore_ascii_case(viewer))
    }
}
