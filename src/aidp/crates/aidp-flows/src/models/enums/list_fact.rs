/// A list of accounts a policy condition reads with `ANY`, `ALL` or `empty`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListFact {
    Authors,
    ApprovedBy,
}
