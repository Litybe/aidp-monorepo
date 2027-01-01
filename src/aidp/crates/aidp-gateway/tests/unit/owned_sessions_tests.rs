use std::collections::HashMap;

use super::*;

fn owners(pairs: &[(&str, &str)]) -> HashSet<(String, String)> {
    pairs
        .iter()
        .map(|(provider, id)| (provider.to_string(), id.to_string()))
        .collect()
}

fn listed(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs
        .iter()
        .map(|(provider, id)| (provider.to_string(), id.to_string()))
        .collect()
}

fn kept(
    listed: Vec<(String, String)>,
    owners: &HashSet<(String, String)>,
) -> Vec<(String, String)> {
    keep_owners(listed, |id| id.as_str(), owners)
}

#[test]
fn a_session_announced_twice_is_kept_under_its_owner() {
    let found = kept(
        listed(&[("claude", "s1"), ("free", "s1"), ("claude", "s2")]),
        &owners(&[("free", "s1")]),
    );
    assert_eq!(found, listed(&[("free", "s1"), ("claude", "s2")]));
}

#[test]
fn without_an_owner_every_announcement_stays() {
    let all = listed(&[("claude", "s1"), ("free", "s1")]);
    assert_eq!(kept(all.clone(), &owners(&[])), all);
}

/// A program that exists, whatever the machine has installed.
fn existing_program() -> String {
    std::env::current_exe()
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

#[test]
fn a_request_with_its_own_program_is_not_resolved() {
    let mut request = StartTerminalRequest {
        provider: "claude".to_string(),
        program: "claude".to_string(),
        args: vec!["--resume".to_string(), "x".to_string()],
        claude_session_id: Some("x".to_string()),
        env: HashMap::new(),
        ..Default::default()
    };
    resolve_command(&mut request, &[]).unwrap();
    assert_eq!(request.args, ["--resume", "x"]);
}

#[test]
fn a_new_alias_session_gets_its_id_from_the_provider_and_is_recorded_under_the_alias() {
    use aidp_provider_claude::models::ClaudeCodeProvider;
    let alias: Arc<dyn AgentProvider> = Arc::new(
        ClaudeCodeProvider::new(Arc::new(aidp_testkit::fake_git::FakeGit::new()))
            .with_entry(Some(existing_program()), Vec::new())
            .with_alias("free", &aidp_agents::ProviderEntry::default()),
    );
    let mut request = StartTerminalRequest {
        provider: "free".to_string(),
        cwd: "/work".to_string(),
        ..Default::default()
    };
    resolve_command(&mut request, &[alias]).unwrap();
    let id = request.provider_session_id.clone().expect("an id");
    assert_eq!(request.claude_session_id.as_deref(), Some(id.as_str()));
    assert!(request
        .args
        .windows(2)
        .any(|pair| pair == ["--session-id", id.as_str()]));
    let state = aidp_testkit::temp_workspace::TempWorkspace::new("owned-alias");
    record(state.path(), "free", &id, "/work", "t").unwrap();
    let rows = rows_of(state.path(), "free");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].session_id, id);
    assert!(rows_of(state.path(), "claude").is_empty());
}

#[test]
fn a_resolved_terminal_drops_the_inherited_login_of_the_host() {
    use aidp_provider_claude::models::ClaudeCodeProvider;
    let entry = aidp_agents::ProviderEntry {
        env: [("ANTHROPIC_BASE_URL".to_string(), "http://x".to_string())].into(),
        ..aidp_agents::ProviderEntry::default()
    };
    let alias: Arc<dyn AgentProvider> = Arc::new(
        ClaudeCodeProvider::new(Arc::new(aidp_testkit::fake_git::FakeGit::new()))
            .with_entry(Some(existing_program()), Vec::new())
            .with_alias("free", &entry),
    );
    let mut request = StartTerminalRequest {
        provider: "free".to_string(),
        ..Default::default()
    };
    resolve_command(&mut request, &[alias]).unwrap();
    assert!(request
        .env_remove
        .iter()
        .any(|name| name == "CLAUDE_CODE_OAUTH_TOKEN"));
    assert!(!request
        .env_remove
        .iter()
        .any(|name| name == "ANTHROPIC_BASE_URL"));
}

#[test]
fn an_unknown_provider_is_refused() {
    let mut request = StartTerminalRequest {
        provider: "nobody".to_string(),
        ..Default::default()
    };
    assert!(resolve_command(&mut request, &[]).is_err());
}
