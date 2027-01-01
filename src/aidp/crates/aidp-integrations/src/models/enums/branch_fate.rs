/// What a merge does with the head branch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BranchFate {
    Delete,
    Keep,
}
