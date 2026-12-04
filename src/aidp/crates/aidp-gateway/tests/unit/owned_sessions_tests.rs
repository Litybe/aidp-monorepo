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
fn an_unknown_provider_is_refused() {
    let mut request = StartTerminalRequest {
        provider: "nobody".to_string(),
        ..Default::default()
    };
    assert!(resolve_command(&mut request, &[]).is_err());
}
