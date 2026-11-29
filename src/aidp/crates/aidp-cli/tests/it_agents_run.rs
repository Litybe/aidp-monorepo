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
#[cfg(unix)]
const GEMINI_REPLY: &str = "pong from gemini";

#[cfg(unix)]
fn fake_gemini(ws: &aidp_testkit::TempWorkspace) -> (std::path::PathBuf, std::path::PathBuf) {
    use std::os::unix::fs::PermissionsExt;
    let report = ws.child("gemini-seen.txt");
    let script = ws.child("gemini");
    let body = format!(
        "#!/bin/sh\nprompt=$(cat)\nprintf '%s|%s|%s' \"$*\" \"$GOOGLE_GENAI_USE_GCA\" \"$prompt\" > '{}'\necho '{{\"type\":\"init\",\"session_id\":\"s-1\",\"model\":\"pro\"}}'\necho '{{\"type\":\"message\",\"role\":\"assistant\",\"content\":\"{GEMINI_REPLY}\"}}'\necho '{{\"type\":\"result\",\"status\":\"success\",\"stats\":{{\"input_tokens\":3,\"output_tokens\":2,\"cached\":0,\"duration_ms\":5}}}}'\n",
        report.display()
    );
    std::fs::write(&script, body).unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    (script, report)
}

/// A gemini entry runs the task through the neutral start/events contract: the reply is printed,
/// the CLI got the mapped model, the approval mode, the entry env and the task on stdin.
#[cfg(unix)]
#[test]
fn gemini_task_prints_the_reply_through_the_neutral_contract() {
    let ws = workspace();
    write_config(&ws);
    let (script, report) = fake_gemini(&ws);
    let output = aidp(&ws)
        .env("AIDP_GEMINI_BIN", &script)
        .args([
            "agents",
            "run",
            "--provider",
            GEMINI_PROVIDER,
            "--prompt",
            "ping",
        ])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), GEMINI_REPLY);
    assert_eq!(
        std::fs::read_to_string(report).unwrap(),
        "--output-format stream-json --approval-mode auto_edit --model pro|true|ping"
    );
}

/// A gemini entry whose CLI is missing fails naming the override variable, and prints no reply.
#[test]
fn gemini_task_without_the_cli_names_the_override() {
    let ws = workspace();
    write_config(&ws);
    let empty = ws.child("empty-path");
    std::fs::create_dir_all(&empty).unwrap();
    let output = aidp(&ws)
        .env_remove("AIDP_GEMINI_BIN")
        .env("PATH", &empty)
        .args([
            "agents",
            "run",
            "--provider",
            GEMINI_PROVIDER,
            "--prompt",
            "ping",
        ])
        .output()
        .unwrap();
    assert_ne!(output.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&output.stderr).contains("AIDP_GEMINI_BIN"));
    assert!(output.stdout.is_empty());
}

const ROUTING_CONFIG: &str = r#"{"providers":{"gem":{"runner":"gemini","env":{"GOOGLE_GENAI_USE_GCA":"true"},"models":{"sonnet":"pro"}}},"routing":{"default":["gem"]}}"#;
const DECISIONS_FILE: &str = "routing-decisions.jsonl";

fn write_routing_config(ws: &aidp_testkit::TempWorkspace) {
    let directory = ws.child("home").join(".aidp");
    std::fs::create_dir_all(&directory).unwrap();
    std::fs::write(directory.join("config.json"), ROUTING_CONFIG).unwrap();
}

/// New: `--provider auto` takes the provider of the matrix, runs the task on it like an explicit
/// id, and appends the decision to the gateway log.
#[cfg(unix)]
#[test]
fn auto_task_runs_on_the_provider_the_matrix_chose_and_logs_the_decision() {
    let ws = workspace();
    write_routing_config(&ws);
    let (script, _report) = fake_gemini(&ws);
    let output = aidp(&ws)
        .env("AIDP_GEMINI_BIN", &script)
        .args(["agents", "run", "--provider", "auto", "--prompt", "ping"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), GEMINI_REPLY);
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

#[cfg(unix)]
const ALLOW_CONFIG: &str = r#"{"providers":{"gem":{"runner":"gemini","unenforced_rules":"allow","models":{"sonnet":"pro"}}}}"#;

/// New: a delegated Gemini launch carrying a restriction it cannot enforce (`auto` mode) is
/// refused by default naming `bypass`, and under the opt-in prints the warning on stderr only.
#[cfg(unix)]
#[test]
fn a_delegated_launch_prints_what_gemini_does_not_enforce_on_stderr() {
    let ws = workspace();
    write_config(&ws);
    let (script, _report) = fake_gemini(&ws);
    let refused = aidp(&ws)
        .env("AIDP_GEMINI_BIN", &script)
        .args([
            "agents",
            "run",
            "--provider",
            GEMINI_PROVIDER,
            "--permission-mode",
            "auto",
            "--prompt",
            "ping",
        ])
        .output()
        .unwrap();
    assert_ne!(refused.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&refused.stderr).contains("bypass"));
    assert!(refused.stdout.is_empty());

    let directory = ws.child("home").join(".aidp");
    std::fs::write(directory.join("config.json"), ALLOW_CONFIG).unwrap();
    let allowed = aidp(&ws)
        .env("AIDP_GEMINI_BIN", &script)
        .args([
            "agents",
            "run",
            "--provider",
            GEMINI_PROVIDER,
            "--permission-mode",
            "auto",
            "--prompt",
            "ping",
        ])
        .output()
        .unwrap();
    assert_eq!(allowed.status.code(), Some(0), "{allowed:?}");
    assert_eq!(
        String::from_utf8_lossy(&allowed.stdout).trim(),
        GEMINI_REPLY
    );
    let stderr = String::from_utf8_lossy(&allowed.stderr);
    assert!(
        stderr.contains("warning") && stderr.contains("`auto`"),
        "{stderr}"
    );
}

/// New: the other providers' credentials of the daemon environment never reach the Gemini child.
#[cfg(unix)]
#[test]
fn the_gemini_child_does_not_inherit_anthropic_credentials() {
    use std::os::unix::fs::PermissionsExt;
    let ws = workspace();
    write_config(&ws);
    let report = ws.child("env-seen.txt");
    let script = ws.child("gemini");
    let body = format!(
        "#!/bin/sh\ncat >/dev/null\nprintf '%s|%s' \"$ANTHROPIC_API_KEY\" \"$CLAUDE_CODE_OAUTH_TOKEN\" > '{}'\necho '{{\"type\":\"message\",\"role\":\"assistant\",\"content\":\"{GEMINI_REPLY}\"}}'\necho '{{\"type\":\"result\",\"status\":\"success\"}}'\n",
        report.display()
    );
    std::fs::write(&script, body).unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let output = aidp(&ws)
        .env("AIDP_GEMINI_BIN", &script)
        .env("ANTHROPIC_API_KEY", INHERITED_API_KEY)
        .env("CLAUDE_CODE_OAUTH_TOKEN", HOST_TOKEN)
        .args([
            "agents",
            "run",
            "--provider",
            GEMINI_PROVIDER,
            "--prompt",
            "ping",
        ])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(std::fs::read_to_string(report).unwrap(), "|");
}

/// New: Ctrl-C (SIGINT sent to `aidp` alone, as the agent runs in its own process group) stops
/// the agent too and exits with the conventional interrupt code.
#[cfg(unix)]
#[test]
fn an_interrupt_stops_the_agent_and_exits_130() {
    use std::os::unix::fs::PermissionsExt;
    let ws = workspace();
    write_config(&ws);
    let pid_file = ws.child("agent.pid");
    let script = ws.child("gemini");
    let body = format!(
        "#!/bin/sh\necho $$ > '{}'\nexec sleep 300\n",
        pid_file.display()
    );
    std::fs::write(&script, body).unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut command = aidp(&ws);
    command.env("AIDP_GEMINI_BIN", &script).args([
        "agents",
        "run",
        "--provider",
        GEMINI_PROVIDER,
        "--prompt",
        "ping",
    ]);
    let running = std::thread::spawn(move || command.output().unwrap());
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    let agent_pid = loop {
        if let Some(pid) = std::fs::read_to_string(&pid_file)
            .ok()
            .and_then(|text| text.trim().parse::<u32>().ok())
        {
            break pid;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "the agent never started"
        );
        std::thread::sleep(std::time::Duration::from_millis(20));
    };
    std::thread::sleep(std::time::Duration::from_millis(300));
    let parent = std::process::Command::new("ps")
        .args(["-o", "ppid=", "-p", &agent_pid.to_string()])
        .output()
        .unwrap();
    let aidp_pid = String::from_utf8_lossy(&parent.stdout).trim().to_string();
    let signalled = std::process::Command::new("kill")
        .args(["-INT", &aidp_pid])
        .status()
        .unwrap();
    assert!(signalled.success(), "kill -INT {aidp_pid}");
    let output = running.join().unwrap();
    assert_eq!(output.status.code(), Some(130), "{output:?}");
    let gone = || {
        !std::process::Command::new("kill")
            .args(["-0", &agent_pid.to_string()])
            .stderr(std::process::Stdio::null())
            .status()
            .unwrap()
            .success()
    };
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while !gone() {
        assert!(std::time::Instant::now() < deadline, "the agent survived");
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}
