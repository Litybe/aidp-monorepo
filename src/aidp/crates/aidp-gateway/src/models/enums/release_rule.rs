/// How the worktree of a ticket is released.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReleaseRule {
    /// Delete on the local state alone.
    Local,
    /// Look up the merged head commit first, so a squash-merged branch counts as pushed.
    MergedOid,
    /// Only a releasable ticket: guards a `blocked` status that is not `pr-closed`.
    PrClosedOnly,
}
