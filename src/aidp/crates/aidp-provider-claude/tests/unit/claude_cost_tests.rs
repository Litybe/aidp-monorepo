use aidp_core::process_runner::ScriptedProcessRunner;
use super::*;
use crate::claude_provider::ClaudeCodeProvider;
use aidp_agents::AgentProvider;
use std::sync::Arc;

const MODEL: &str = "claude-sonnet-4-5";
const LOCAL_MODEL: &str = "local-model";
const REPORTED: f64 = 42.0;

const USAGE: TokenUsage = TokenUsage {
    input: 1_000_000,
    output: 1_000_000,
    cache_creation: 0,
    cache_read: 0,
};

const ENDPOINT_ENV: &str =
    r#""env":{"ANTHROPIC_BASE_URL":"http://127.0.0.1:4000","ANTHROPIC_AUTH_TOKEN":"x"}"#;

fn alias(entry_json: &str) -> ClaudeCodeProvider {
    let entry: ProviderEntry = serde_json::from_str(entry_json).unwrap();
    ClaudeCodeProvider::new(Arc::new(ScriptedProcessRunner::new()))
        .with_alias("free", &entry)
}

/// The real Anthropic endpoint trusts the cost the CLI reported.
#[test]
fn the_real_endpoint_trusts_the_reported_cost() {
    let plain = ClaudeCodeProvider::new(Arc::new(ScriptedProcessRunner::new()));
    assert_eq!(
        plain.cost_usd(Some(MODEL), &USAGE, Some(REPORTED)),
        Some(REPORTED)
    );
}

/// An alias on its own endpoint ignores the reported cost; with no `prices` the session is free.
#[test]
fn an_endpoint_alias_without_prices_costs_nothing() {
    let free = alias(&format!("{{{ENDPOINT_ENV}}}"));
    assert_eq!(
        free.cost_usd(Some(MODEL), &USAGE, Some(REPORTED)),
        Some(0.0)
    );
}

/// An alias on its own endpoint prices tokens with its entry; a model it does not list is free.
#[test]
fn an_endpoint_alias_prices_tokens_with_its_prices() {
    let priced = alias(&format!(
        r#"{{{ENDPOINT_ENV},"prices":{{"{LOCAL_MODEL}":{{"input":1.0,"output":2.0}}}}}}"#
    ));
    assert_eq!(
        priced.cost_usd(Some(LOCAL_MODEL), &USAGE, Some(REPORTED)),
        Some(3.0)
    );
    assert_eq!(
        priced.cost_usd(Some(MODEL), &USAGE, Some(REPORTED)),
        Some(0.0)
    );
}

/// A session records its tier: an alias prices it through the model the tier maps to; unpriced is free.
#[test]
fn an_endpoint_alias_prices_a_tier_through_its_models() {
    let priced = alias(&format!(
        r#"{{{ENDPOINT_ENV},"models":{{"high":"{LOCAL_MODEL}","low":"other"}},"prices":{{"{LOCAL_MODEL}":{{"input":1.0,"output":2.0}}}}}}"#
    ));
    assert_eq!(
        priced.cost_usd(Some("high"), &USAGE, Some(REPORTED)),
        Some(3.0)
    );
    assert_eq!(
        priced.cost_usd(Some("low"), &USAGE, Some(REPORTED)),
        Some(0.0)
    );
}
