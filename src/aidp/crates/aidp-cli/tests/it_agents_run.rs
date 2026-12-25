//! `aidp agents run --provider <id>`: one task on a provider outside the daemon, reply on stdout.

use crate::common::*;
use aidp_core::host_runner::{install, RunnerGuard};
use aidp_core::process_runner::{ProcessRunner, ProcessSpec, SpawnedChild};
use aidp_core::sync::lock;
use std::io::{Cursor, Read, Write};
use std::path::PathBuf;
use std::process::Output;
use std::sync::{Arc, Mutex};

const ALIAS_PROVIDER: &str = "free";
const NO_RUNNER_PROVIDER: &str = "other";
const SOURCE_VARIABLE: &str = "FREE_LLM_KEY";
#[cfg(unix)]
const SECRET: &str = "sk-router-secret-91c2";
const INHERITED_API_KEY: &str = "inherited-api-key";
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
const GEMINI_REPLY: &str = "pong from gemini";
const GEMINI_EVENTS: &str = r#"{"type":"init","session_id":"s-1","model":"pro"}
{"type":"message","role":"assistant","content":"pong from gemini"}
{"type":"result","status":"success","stats":{"input_tokens":3,"output_tokens":2,"cached":0,"duration_ms":5}}
"#;

/// A `gemini` in memory: records each launch and its stdin, and answers [`GEMINI_EVENTS`].
#[derive(Default)]
struct FakeGemini {
    launches: Mutex<Vec<ProcessSpec>>,
    prompt: Arc<Mutex<Vec<u8>>>,
}

impl FakeGemini {
    /// The runner, installed until the guard drops, and the file `AIDP_GEMINI_BIN` must name.
    fn install(ws: &aidp_testkit::TempWorkspace) -> (Arc<Self>, RunnerGuard, PathBuf) {
        let program = ws.child("gemini");
        std::fs::write(&program, "").unwrap();
        let gemini = Arc::new(Self::default());
        let guard = install(gemini.clone());
        (gemini, guard, program)
    }

    fn only_launch(&self) -> ProcessSpec {
        let launches = lock(&self.launches);
        assert_eq!(launches.len(), 1);
        launches[0].clone()
    }
}

impl ProcessRunner for FakeGemini {
    fn output(&self, _spec: &ProcessSpec) -> std::io::Result<Output> {
        Err(std::io::ErrorKind::Unsupported.into())
    }

    fn spawn(&self, spec: &ProcessSpec) -> std::io::Result<Box<dyn SpawnedChild>> {
        lock(&self.launches).push(spec.clone());
        Ok(Box::new(GeminiChild {
            prompt: self.prompt.clone(),
        }))
    }
}

struct GeminiChild {
    prompt: Arc<Mutex<Vec<u8>>>,
}

impl SpawnedChild for GeminiChild {
    fn take_stdout(&mut self) -> Option<Box<dyn Read + Send>> {
        Some(Box::new(Cursor::new(GEMINI_EVENTS)))
    }

    fn take_stdin(&mut self) -> Option<Box<dyn Write + Send>> {
        Some(Box::new(PromptPipe(self.prompt.clone())))
    }

    fn take_stderr(&mut self) -> Option<Box<dyn Read + Send>> {
        Some(Box::new(std::io::empty()))
    }

    fn id(&self) -> Option<u32> {
        None
    }

    fn wait(&mut self) -> std::io::Result<i32> {
        Ok(0)
    }

    fn try_wait(&mut self) -> std::io::Result<Option<i32>> {
        Ok(Some(0))
    }

    fn kill(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

struct PromptPipe(Arc<Mutex<Vec<u8>>>);

impl Write for PromptPipe {
    fn write(&mut self, buffer: &[u8]) -> std::io::Result<usize> {
        lock(&self.0).write(buffer)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// A gemini entry runs the task through the neutral start/events contract: the reply is printed,
/// the CLI got the mapped model, the approval mode, the entry env and the task on stdin.
#[test]
fn gemini_task_prints_the_reply_through_the_neutral_contract() {
    let ws = workspace();
    write_config(&ws);
    let (gemini, _guard, program) = FakeGemini::install(&ws);
    let output = aidp(&ws)
        .env("AIDP_GEMINI_BIN", &program)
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
    let launch = gemini.only_launch();
    assert_eq!(
        launch.args.join(" "),
        "--output-format stream-json --approval-mode auto_edit --model pro"
    );
    assert_eq!(launch.envs["GOOGLE_GENAI_USE_GCA"], "true");
    assert_eq!(
        String::from_utf8_lossy(&lock(&gemini.prompt)).trim(),
        "ping"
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
#[test]
fn auto_task_runs_on_the_provider_the_matrix_chose_and_logs_the_decision() {
    let ws = workspace();
    write_routing_config(&ws);
    let (_gemini, _guard, program) = FakeGemini::install(&ws);
    let output = aidp(&ws)
        .env("AIDP_GEMINI_BIN", &program)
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

const ALLOW_CONFIG: &str = r#"{"providers":{"gem":{"runner":"gemini","unenforced_rules":"allow","models":{"sonnet":"pro"}}}}"#;

/// New: a delegated Gemini launch carrying a restriction it cannot enforce (`auto` mode) is
/// refused by default naming `bypass`, and under the opt-in logs the warning on stderr only.
#[test]
fn a_delegated_launch_logs_what_gemini_does_not_enforce_on_stderr() {
    let ws = workspace();
    write_config(&ws);
    let (_gemini, _guard, program) = FakeGemini::install(&ws);
    let refused = aidp(&ws)
        .env("AIDP_GEMINI_BIN", &program)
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
        .env("AIDP_GEMINI_BIN", &program)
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
        stderr.contains("unenforced restrictions") && stderr.contains("`auto`"),
        "{stderr}"
    );
}

/// New: the other providers' credentials of the daemon environment never reach the Gemini child.
#[test]
fn the_gemini_child_does_not_inherit_anthropic_credentials() {
    let ws = workspace();
    write_config(&ws);
    let (gemini, _guard, program) = FakeGemini::install(&ws);
    let output = aidp(&ws)
        .env("AIDP_GEMINI_BIN", &program)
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
    let launch = gemini.only_launch();
    for credential in ["ANTHROPIC_API_KEY", "CLAUDE_CODE_OAUTH_TOKEN"] {
        assert!(!launch.envs.contains_key(credential));
        assert!(launch.env_remove.iter().any(|name| name == credential));
    }
}
