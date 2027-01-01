//! Reading the GitHub quotas through `gh api rate_limit`, a call GitHub does not count.

pub const GH_RATE_LIMIT_PATH: &str = "rate_limit";
pub const MESSAGE_NO_RATE_LIMIT: &str = "gh api rate_limit returned no JSON";
