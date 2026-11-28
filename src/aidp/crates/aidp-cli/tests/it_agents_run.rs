//! `aidp agents run --provider <id>`: one task on a provider outside the daemon, reply on stdout.

use crate::common::*;

const ALIAS_PROVIDER: &str = "free";
const NO_RUNNER_PROVIDER: &str = "other";
const SOURCE_VARIABLE: &str = "FREE_LLM_KEY";
const SECRET: &str = "sk-router-secret-91c2";
const INHERITED_API_KEY: &str = "inherited-api-key";
const HOST_TOKEN: &str = "host-oauth-token";
const REPLY: &str = "pong from the alias";
const CONFIG: &str = r#"{"providers":{"free":{"runner":"claude","env":{"ANTHROPIC_BASE_URL":"http://127.0.0.1:4000"},"env_from":{"ANTHROPIC_AUTH_TOKEN":"FREE_LLM_KEY"},"models":{"sonnet":"auto:coding"}},"other":{"program":"other-cli"}}}"#;

fn write_config(ws: &aidp_testkit::TempWorkspace) {
    let directory = ws.child("home").join(".aidp");
    std::fs::create_dir_all(&directory).unwrap();
    std::fs::write(directory.join("config.json"), CONFIG).unwrap();
}

#[cfg(unix)]
fn fake_claude(ws: &aidp_testkit::TempWorkspace) -> (std::path::PathBuf, std::path::PathBuf) {
    use std::os::unix::fs::PermissionsExt;
    let report = ws.child("seen.txt");
    let script = ws.child("claude");
    let body = format!(
        "#!/bin/sh\nread line\nprintf '%s|%s|%s|%s' \"$ANTHROPIC_AUTH_TOKEN\" \"$ANTHROPIC_API_KEY\" \"$CLAUDE_CODE_OAUTH_TOKEN\" \"$ANTHROPIC_BASE_URL\" > '{}'\necho '{{\"type\":\"result\",\"subtype\":\"success\",\"is_error\":false,\"result\":\"{REPLY}\"}}'\n",
        report.display()
    );
    std::fs::write(&script, body).unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    (script, report)
}

/// The alias runs the task on its own endpoint: the reply is printed, the token reaches the
/// child from the daemon variable, the inherited API key and the host login do not.
#[cfg(unix)]
#[test]
fn alias_task_prints_the_reply_and_keeps_its_own_credentials() {
    let ws = workspace();
    write_config(&ws);
    let (script, report) = fake_claude(&ws);
    let output = aidp(&ws)
        .env("AIDP_CLAUDE_BIN", &script)
        .env(SOURCE_VARIABLE, SECRET)
        .env("ANTHROPIC_API_KEY", INHERITED_API_KEY)
        .env("CLAUDE_CODE_OAUTH_TOKEN", HOST_TOKEN)
        .args([
            "agents",
            "run",
            "--provider",
            ALIAS_PROVIDER,
            "--prompt",
            "ping",
        ])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), REPLY);
    assert_eq!(
        std::fs::read_to_string(report).unwrap(),
        format!("{SECRET}|||http://127.0.0.1:4000")
    );
    let shown = format!("{output:?}");
    assert!(!shown.contains(SECRET));
}

/// A missing token variable fails with its name and never prints a reply.
#[test]
fn missing_source_variable_fails_naming_it() {
    let ws = workspace();
    write_config(&ws);
    let output = aidp(&ws)
        .env_remove(SOURCE_VARIABLE)
        .args([
            "agents",
            "run",
            "--provider",
            ALIAS_PROVIDER,
            "--prompt",
            "ping",
        ])
        .output()
        .unwrap();
    assert_ne!(output.status.code(), Some(0));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains(SOURCE_VARIABLE), "{stderr}");
    assert!(output.stdout.is_empty());
}

/// An entry with no runner and an unknown provider are refused naming themselves.
#[test]
fn provider_without_a_runner_is_refused() {
    let ws = workspace();
    write_config(&ws);
    for provider in [NO_RUNNER_PROVIDER, "ghost"] {
        let output = aidp(&ws)
            .args(["agents", "run", "--provider", provider, "--prompt", "ping"])
            .output()
            .unwrap();
        assert_ne!(output.status.code(), Some(0));
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains(provider), "{stderr}");
    }
}
