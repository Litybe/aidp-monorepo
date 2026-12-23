//! Constants of the main checkout of a project flow.

/// Pipelines that never use the main checkout: they merge in their own temporary worktree.
pub const PIPELINES_WITHOUT_CHECKOUT: [&str; 1] = ["merge-conflict"];
/// `git.checkout` output: the checkout could not be switched (dirty tree).
pub const OUTPUT_BLOCKED: &str = "blocked";
/// `git.checkout` output: the human readable reason of a blocked checkout.
pub const OUTPUT_MESSAGE: &str = "message";
pub const CHECKOUT_BLOCKED_PREFIX: &str = "main checkout not on the branch of the ticket: ";
pub const CHECKOUT_BLOCKED_DEFAULT: &str = "the checkout is blocked";
pub const CHECKOUT_UNEXPECTED: &str = "the branch of the ticket could not be checked out again";
pub const STATE_UNREADABLE: &str =
    "the run state could not be read, the project checkout is not locked";
pub const PROJECT_UNKNOWN: &str =
    "no project matches the ticket, the project checkout is not locked";
