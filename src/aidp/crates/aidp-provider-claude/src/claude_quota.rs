//! The quota of an alias on its own endpoint: the usage a FreeLLMAPI server reports on `/v1/usage`.

use crate::models::constants::claude_credentials::ANTHROPIC_BASE_URL_ENV;
use aidp_agents::{ProviderEntry, QuotaReport, QuotaUsage};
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
    let period = body.get("month")?.as_str()?.to_string();
    let keys = body.get("byKey").and_then(Value::as_array);
    let cap = |field: &str| {
        let caps: Option<Vec<u64>> = keys?.iter().map(|key| key[field].as_u64()).collect();
        caps.filter(|caps| !caps.is_empty())
            .map(|caps| caps.into_iter().fold(0u64, u64::saturating_add))
    };
    Some(QuotaUsage {
        period,
        requests: body["requests"].as_u64().unwrap_or_default(),
        tokens: body["tokens"].as_u64().unwrap_or_default(),
        reset_at: body["resetsAt"]
            .as_str()
            .and_then(aidp_agents::parse_reset_time),
        request_cap: cap("requestCap"),
        token_cap: cap("tokenCap"),
    })
}

#[cfg(test)]
#[path = "../tests/unit/claude_free_quota_tests.rs"]
mod tests;
