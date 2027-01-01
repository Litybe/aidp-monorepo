//! Interactive commands of Claude and its aliases, and the sessions an alias owns.

use std::sync::Arc;

use aidp_agents::{
    AgentProvider, ExternalSessionSummary, InteractiveRequest, OwnedSession, ProviderEntry,
};
use aidp_core::process_runner::ScriptedProcessRunner;

use super::{alias_sessions, alias_summaries};
use crate::claude_provider::ClaudeCodeProvider;

const ID: &str = "11111111-2222-3333-4444-555555555555";
const OPUS: &str = "opus";
const HAIKU: &str = "haiku";
const HIGH: &str = "high";
const UNKNOWN_EFFORT: &str = "turbo";

fn request(session_id: Option<&str>, resume: bool) -> InteractiveRequest {
    InteractiveRequest {
        cwd: "/work".to_string(),
        session_id: session_id.map(str::to_string),
        resume,
        extra_args: vec!["--x".to_string()],
        ..InteractiveRequest::default()
    }
}

fn owned(id: &str, cwd: &str) -> OwnedSession {
    OwnedSession {
        session_id: id.to_string(),
        cwd: cwd.to_string(),
        title: "owned title".to_string(),
        started_at_ms: 1_000,
    }
}

#[test]
fn new_session_passes_the_given_id() {
    let provider = ClaudeCodeProvider::new(Arc::new(ScriptedProcessRunner::new()));
    let command = provider
        .interactive_command(&request(Some(ID), false))
        .unwrap();
    assert_eq!(command.args, ["--session-id", ID, "--x"]);
    assert!(command.env.is_empty());
}

#[test]
fn resume_passes_resume_and_a_bad_id_is_refused() {
    let provider = ClaudeCodeProvider::new(Arc::new(ScriptedProcessRunner::new()));
    let command = provider
        .interactive_command(&request(Some(ID), true))
        .unwrap();
    assert_eq!(command.args, ["--resume", ID, "--x"]);
    assert!(provider
        .interactive_command(&request(Some("a b;"), true))
        .is_err());
}

#[test]
fn alias_command_carries_the_entry_environment() {
    let entry = ProviderEntry {
        env: [("ANTHROPIC_BASE_URL".to_string(), "http://x".to_string())].into(),
        ..ProviderEntry::default()
    };
    let provider =
        ClaudeCodeProvider::new(Arc::new(ScriptedProcessRunner::new())).with_alias("free", &entry);
    let command = provider.interactive_command(&request(None, false)).unwrap();
    assert_eq!(command.args.last().map(String::as_str), Some("--x"));
    assert_eq!(command.env["ANTHROPIC_BASE_URL"], "http://x");
}

#[test]
fn an_alias_on_its_own_endpoint_removes_the_inherited_keys_and_host_login() {
    let entry = ProviderEntry {
        env: [("ANTHROPIC_BASE_URL".to_string(), "http://x".to_string())].into(),
        ..ProviderEntry::default()
    };
    let provider =
        ClaudeCodeProvider::new(Arc::new(ScriptedProcessRunner::new())).with_alias("free", &entry);
    let command = provider.interactive_command(&request(None, false)).unwrap();
    for name in [
        "ANTHROPIC_API_KEY",
        "ANTHROPIC_AUTH_TOKEN",
        "CLAUDE_CODE_OAUTH_TOKEN",
    ] {
        assert!(
            command.env_remove.iter().any(|removed| removed == name),
            "{name}"
        );
    }
    assert!(!command
        .env_remove
        .iter()
        .any(|removed| removed == "ANTHROPIC_BASE_URL"));
}

#[test]
fn a_new_session_without_an_id_gets_a_generated_one_it_passes_and_returns() {
    let provider = ClaudeCodeProvider::new(Arc::new(ScriptedProcessRunner::new()));
    let command = provider.interactive_command(&request(None, false)).unwrap();
    let id = command.session_id.expect("a generated id");
    assert_eq!(command.args, ["--session-id", id.as_str(), "--x"]);
    let given = provider
        .interactive_command(&request(Some(ID), false))
        .unwrap();
    assert_eq!(given.session_id.as_deref(), Some(ID));
    let resumed = provider.interactive_command(&request(None, true)).unwrap();
    assert_eq!(resumed.session_id, None);
}

#[test]
fn an_alias_lists_the_sessions_it_owns_enriched_by_the_scan() {
    let scanned = vec![ExternalSessionSummary {
        id: ID.to_string(),
        cwd: "/work".to_string(),
        git_branch: Some("main".to_string()),
        first_prompt: "from the transcript".to_string(),
        started: None,
        modified: "m".to_string(),
        entrypoint: "cli".to_string(),
        cost_usd: None,
        model: None,
    }];
    let rows = [owned(ID, "/work"), owned("other", "/elsewhere")];
    let all = alias_summaries(&rows, &scanned);
    assert_eq!(all.len(), 2);
    assert_eq!(all[0].first_prompt, "from the transcript");
    assert_eq!(all[1].first_prompt, "owned title");
    let here = alias_sessions(&rows, "/work/", &[]);
    assert_eq!(here.len(), 1);
    assert_eq!(here[0].id, ID);
}

#[test]
fn a_chosen_model_and_effort_reach_the_command() {
    let provider = ClaudeCodeProvider::new(Arc::new(ScriptedProcessRunner::new()));
    let mut chosen = request(Some(ID), false);
    chosen.model = Some(OPUS.to_string());
    chosen.effort = Some(HIGH.to_string());
    let command = provider.interactive_command(&chosen).unwrap();
    assert_eq!(
        command.args,
        ["--session-id", ID, "--model", OPUS, "--effort", HIGH, "--x"]
    );
}

#[test]
fn an_effort_the_model_does_not_take_is_dropped() {
    let provider = ClaudeCodeProvider::new(Arc::new(ScriptedProcessRunner::new()));
    for (model, effort) in [(HAIKU, HIGH), (OPUS, UNKNOWN_EFFORT)] {
        let mut chosen = request(Some(ID), false);
        chosen.model = Some(model.to_string());
        chosen.effort = Some(effort.to_string());
        let command = provider.interactive_command(&chosen).unwrap();
        assert_eq!(command.args, ["--session-id", ID, "--model", model, "--x"]);
    }
}

#[test]
fn the_login_offers_the_built_in_models_and_an_own_endpoint_only_its_entry() {
    let provider = ClaudeCodeProvider::new(Arc::new(ScriptedProcessRunner::new()));
    let ids: Vec<String> = provider
        .models()
        .into_iter()
        .map(|choice| choice.id)
        .collect();
    assert_eq!(ids, ["sonnet", "opus", "fable", HAIKU]);
    let entry = ProviderEntry {
        env: [("ANTHROPIC_BASE_URL".to_string(), "http://x".to_string())].into(),
        models: [("medium".to_string(), "auto:smart".to_string())].into(),
        ..ProviderEntry::default()
    };
    let alias =
        ClaudeCodeProvider::new(Arc::new(ScriptedProcessRunner::new())).with_alias("free", &entry);
    let ids: Vec<String> = alias.models().into_iter().map(|choice| choice.id).collect();
    assert_eq!(ids, ["auto:smart"]);
}
