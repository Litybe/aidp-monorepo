/// What a post-stage scope verdict does to the stage outcome.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScopeConsequence {
    /// The stage stayed inside its scope.
    Clean,
    /// A read-only stage wrote stray files, all restored: the stage keeps its outcome.
    Warned(String),
    /// The stage fails with this reason.
    Failed(String),
}
