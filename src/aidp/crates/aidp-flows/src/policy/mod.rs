//! Approvals policy of a repository: the file format of `.claude/approvals.yml`, read and
//! evaluated here against the facts of a pull request. Pure: the caller gathers the facts.

mod condition;
mod evaluate;
mod glob;
mod parse;
mod people;

pub use condition::parse_condition;
pub use evaluate::evaluate;
pub use glob::{matches_any, matches_pattern};
pub use parse::parse_policy;
pub use people::admits;
