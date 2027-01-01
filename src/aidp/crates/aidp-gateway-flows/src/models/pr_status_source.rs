use aidp_integrations::pr::PrStatus;

/// Read access to the status of the pull request of a ticket key.
pub trait PrStatusSource: Send + Sync {
    /// The status of the key's PR, `None` when it has no PR or cannot be read.
    fn status(&self, key: &str) -> Option<PrStatus>;

    /// Reads a fresh snapshot when a wait must not conclude from cached threads.
    fn refresh(&self, key: &str) -> Option<PrStatus> {
        self.status(key)
    }
}
