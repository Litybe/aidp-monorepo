/// What one dispatcher tick covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TickScope {
    /// Launches, plus the GitHub write-back and the merge and native-run probes.
    Housekeeping,
    /// Launches only: an on-demand start must not block on network housekeeping.
    LaunchOnly,
}
