//! The GitHub quotas of the authenticated user, read through `gh api rate_limit`.

use crate::gh_runner::GhRunner;
use crate::models::constants::gh_args::API_COMMAND;
use crate::models::constants::github_rate_limit::{GH_RATE_LIMIT_PATH, MESSAGE_NO_RATE_LIMIT};
use crate::models::github_rate_bucket::GithubRateBucket;
use crate::models::github_rate_limit::GithubRateLimit;
use crate::models::wire_rate_bucket::WireRateBucket;
use crate::models::wire_rate_limit::WireRateLimit;
use crate::IntegrationError;
use aidp_core::clock::Clock;
use chrono::DateTime;
use serde::Deserialize;
use serde_json::Value;

fn bucket(quota: Option<WireRateBucket>) -> Option<GithubRateBucket> {
    let quota = quota?;
    let reset = i64::try_from(quota.reset?).ok()?;
    Some(GithubRateBucket {
        limit: quota.limit?,
        remaining: quota.remaining?,
        used: quota.used.unwrap_or_default(),
        reset_at: aidp_util::time::iso_millis(DateTime::from_timestamp(reset, 0)?),
    })
}

/// The GraphQL and REST quotas; the call itself costs nothing against them.
pub fn rate_limit(
    runner: &dyn GhRunner,
    clock: &dyn Clock,
) -> Result<GithubRateLimit, IntegrationError> {
    let args = [API_COMMAND, GH_RATE_LIMIT_PATH].map(str::to_string);
    let response: Value = serde_json::from_str(&runner.run(&args)?)
        .map_err(|_| IntegrationError::upstream(MESSAGE_NO_RATE_LIMIT))?;
    let quotas = WireRateLimit::deserialize(response)
        .unwrap_or_default()
        .resources
        .unwrap_or_default();
    Ok(GithubRateLimit {
        graphql: bucket(quotas.graphql),
        core: bucket(quotas.core),
        fetched_at: clock.now_rfc3339(),
    })
}

#[cfg(test)]
#[path = "../tests/unit/github_rate_limit_tests.rs"]
mod tests;
