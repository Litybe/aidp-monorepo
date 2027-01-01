//! The quota of an alias on its own endpoint: the usage a FreeLLMAPI server reports on `/v1/usage`.

use crate::models::constants::claude_credentials::ANTHROPIC_BASE_URL_ENV;
use crate::models::free_usage::FreeUsage;
use aidp_agents::{ProviderEntry, QuotaReport, QuotaUsage};
use serde::Deserialize;
use serde_json::Value;

use crate::models::constants::claude_quota::{
    ERROR_NO_KEY, ERROR_REFUSED, HTTP_TIMEOUT, KEY_ENVS, STATUS_FORBIDDEN, STATUS_UNAUTHORIZED,
    USAGE_PATH,
};

/// The usage behind the entry's `ANTHROPIC_BASE_URL`; `None` without a base URL or a usage route.
pub(crate) fn free_llm_report(id: &str, entry: &ProviderEntry) -> Option<QuotaReport> {
    let env = entry.resolved_env(id, |name| std::env::var(name).ok());
    let base = entry.env.get(ANTHROPIC_BASE_URL_ENV)?.trim_end_matches('/');
    let key = env
        .ok()
        .and_then(|env| KEY_ENVS.iter().find_map(|name| env.get(*name).cloned()));
    let Some(key) = key else {
        return Some(QuotaReport::failed(ERROR_NO_KEY));
    };
    let agent = ureq::AgentBuilder::new()
        .timeout(HTTP_TIMEOUT)
        .redirects(0)
        .build();
    match agent
        .get(&format!("{base}{USAGE_PATH}"))
        .set("Authorization", &format!("Bearer {key}"))
        .call()
    {
        Ok(response) => {
            let body: Value = response.into_json().ok()?;
            map_free_usage(&body).map(|usage| QuotaReport {
                usage: Some(usage),
                ..QuotaReport::default()
            })
        }
        Err(ureq::Error::Status(STATUS_UNAUTHORIZED | STATUS_FORBIDDEN, _)) => {
            Some(QuotaReport::failed(ERROR_REFUSED))
        }
        Err(_) => None,
    }
}

/// Maps a FreeLLMAPI `/v1/usage` body; `None` without a `month`. A cap is the sum of the keys'
/// caps, `None` as soon as one key has none (unlimited).
pub fn map_free_usage(body: &Value) -> Option<QuotaUsage> {
    let free = FreeUsage::deserialize(body).ok()?;
    let period = free.month?;
    let cap = |caps: Vec<Option<u64>>| {
        let caps: Option<Vec<u64>> = caps.into_iter().collect();
        caps.filter(|caps| !caps.is_empty())
            .map(|caps| caps.into_iter().fold(0u64, u64::saturating_add))
    };
    let keys = free.by_key.unwrap_or_default();
    Some(QuotaUsage {
        period,
        requests: free.requests,
        tokens: free.tokens,
        reset_at: free
            .resets_at
            .as_deref()
            .and_then(aidp_agents::parse_reset_time),
        request_cap: cap(keys.iter().map(|key| key.request_cap).collect()),
        token_cap: cap(keys.iter().map(|key| key.token_cap).collect()),
    })
}

#[cfg(test)]
#[path = "../tests/unit/claude_free_quota_tests.rs"]
mod tests;
