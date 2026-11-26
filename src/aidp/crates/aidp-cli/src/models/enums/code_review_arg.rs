use aidp_flows::models::constants::policy::{CODE_REVIEW_FAIL, CODE_REVIEW_PASS};

/// Answer of the review of a pull request accepted by `--code-review`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
pub enum CodeReviewArg {
    /// The review ended with nothing left to fix.
    Pass,
    /// The review ended with a finding still open.
    Fail,
}

impl CodeReviewArg {
    /// The value the `claude/code_review` classifier holds.
    pub fn answer(self) -> &'static str {
        match self {
            CodeReviewArg::Pass => CODE_REVIEW_PASS,
            CodeReviewArg::Fail => CODE_REVIEW_FAIL,
        }
    }
}
