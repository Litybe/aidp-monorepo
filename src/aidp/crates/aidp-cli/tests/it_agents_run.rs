//! `aidp agents run --provider <id>`: one task on a provider outside the daemon, reply on stdout.

use crate::common::*;

const ALIAS_PROVIDER: &str = "free";
const NO_RUNNER_PROVIDER: &str = "other";
const SOURCE_VARIABLE: &str = "FREE_LLM_KEY";
#[cfg(unix)]
const SECRET: &str = "sk-router-secret-91c2";
#[cfg(unix)]
const INHERITED_API_KEY: &str = "inherited-api-key";
#[cfg(unix)]
const HOST_TOKEN: &str = "host-oauth-token";
#[cfg(unix)]
const REPLY: &str = "pong from the alias";
const CONFIG: &str = r#"{"providers":{"free":{"runner":"claude","env":{"ANTHROPIC_BASE_URL":"http://127.0.0.1:4000"},"env_from":{"ANTHROPIC_AUTH_TOKEN":"FREE_LLM_KEY"},"models":{"sonnet":"auto:coding"}},"other":{"program":"other-cli"},"gem":{"runner":"gemini","env":{"GOOGLE_GENAI_USE_GCA":"true"},"models":{"sonnet":"pro"}}}}"#;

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

const GEMINI_PROVIDER: &str = "gem";
const GEMINI_BIN: &str = "AIDP_GEMINI_BIN";

/// `aidp agents run` on a machine without the Gemini CLI: everything before the launch happens.
fn run_without_gemini(ws: &aidp_testkit::TempWorkspace, args: &[&str]) -> std::process::Output {
    let empty = ws.child("empty-path");
    std::fs::create_dir_all(&empty).unwrap();
    aidp(ws)
        .env_remove(GEMINI_BIN)
        .env("PATH", &empty)
        .args(["agents", "run", "--prompt", "ping"])
        .args(args)
        .output()
        .unwrap()
}

/// A gemini entry whose CLI is missing fails naming the override variable, and prints no reply.
#[test]
fn gemini_task_without_the_cli_names_the_override() {
    let ws = workspace();
    write_config(&ws);
    let output = run_without_gemini(&ws, &["--provider", GEMINI_PROVIDER]);
    assert_ne!(output.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&output.stderr).contains(GEMINI_BIN));
    assert!(output.stdout.is_empty());
}

const ROUTING_CONFIG: &str = r#"{"providers":{"gem":{"runner":"gemini","env":{"GOOGLE_GENAI_USE_GCA":"true"},"models":{"sonnet":"pro"}}},"routing":{"default":["gem"]}}"#;
const DECISIONS_FILE: &str = "routing-decisions.jsonl";

fn write_routing_config(ws: &aidp_testkit::TempWorkspace) {
    let directory = ws.child("home").join(".aidp");
    std::fs::create_dir_all(&directory).unwrap();
    std::fs::write(directory.join("config.json"), ROUTING_CONFIG).unwrap();
}

/// `--provider auto` launches the provider of the matrix and appends the decision to the gateway log.
#[test]
fn auto_task_launches_the_provider_the_matrix_chose_and_logs_the_decision() {
    let ws = workspace();
    write_routing_config(&ws);
    let output = run_without_gemini(&ws, &["--provider", "auto"]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains(GEMINI_BIN), "{stderr}");
    let log = ws
        .child("home")
        .join(".aidp")
        .join("gateway")
        .join(DECISIONS_FILE);
    let line: serde_json::Value =
        serde_json::from_str(std::fs::read_to_string(log).unwrap().trim()).unwrap();
    assert_eq!(line["kind"], "delegation");
    assert_eq!(line["chosen"], GEMINI_PROVIDER);
    assert_eq!(line["promptChars"], 4);
}

/// New: `aidp agents route` prints the decision as JSON and writes nothing.
#[test]
fn route_prints_the_decision_without_logging_it() {
    let ws = workspace();
    write_routing_config(&ws);
    let output = aidp(&ws)
        .args(["agents", "route", "--role", "planner"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let decision: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(decision["rule"], "default");
    assert_eq!(decision["chosen"], GEMINI_PROVIDER);
    assert_eq!(decision["noneAvailable"], false);
    assert!(!ws
        .child("home")
        .join(".aidp")
        .join("gateway")
        .join(DECISIONS_FILE)
        .exists());
}

const ALLOW_CONFIG: &str = r#"{"providers":{"gem":{"runner":"gemini","unenforced_rules":"allow","models":{"sonnet":"pro"}}}}"#;

/// A delegated Gemini launch carrying a restriction it cannot enforce (`auto` mode) is refused by
/// default naming `bypass`, and goes on to the launch under the opt-in.
#[test]
fn a_restriction_gemini_does_not_enforce_is_refused_unless_the_entry_allows_it() {
    let ws = workspace();
    write_config(&ws);
    let launch = ["--provider", GEMINI_PROVIDER, "--permission-mode", "auto"];
    let refused = run_without_gemini(&ws, &launch);
    assert_ne!(refused.status.code(), Some(0));
    let stderr = String::from_utf8_lossy(&refused.stderr);
    assert!(
        stderr.contains("bypass") && !stderr.contains(GEMINI_BIN),
        "{stderr}"
    );
    assert!(refused.stdout.is_empty());

    let directory = ws.child("home").join(".aidp");
    std::fs::write(directory.join("config.json"), ALLOW_CONFIG).unwrap();
    let allowed = run_without_gemini(&ws, &launch);
    let stderr = String::from_utf8_lossy(&allowed.stderr);
    assert!(stderr.contains(GEMINI_BIN), "{stderr}");
    assert!(allowed.stdout.is_empty());
}
