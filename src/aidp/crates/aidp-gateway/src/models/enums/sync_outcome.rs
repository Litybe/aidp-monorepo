use aidp_tickets::github_sync::Report;

/// What one background pass of the GitHub ticket source did.
#[derive(Debug)]
pub enum SyncOutcome {
    Offline,
    Synced(Report),
    /// The label write-back: how many labels were pushed, and what GitHub refused.
    Pushed {
        pushed: u32,
        errors: Vec<String>,
    },
}
