//! Who a `gh.merge` of a flow run answers to.

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MergeAuthority {
    /// Asked by hand: a human act, never held back.
    Manual,
    /// A `human` step of the run approved it.
    Human,
    /// The approvals policy or a non-default target allows it, pinned to this commit when given.
    Policy(Option<String>),
    Refused,
}
