/// How a condition reads a list of accounts: one match is enough, or every account must match.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Quantifier {
    Any,
    All,
}
