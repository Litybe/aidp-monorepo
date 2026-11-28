//! The `claude` command line of a launched session, recorded and compared with a fixture.

use std::collections::BTreeMap;
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use crate::bus::Bus;
use crate::projects::Projects;
use crate::sessions::{Launch, SessionManager, StartRequest};
use aidp_core::process_runner::{ProcessRunner, ProcessSpec, SpawnedChild};
use aidp_testkit::{EnvGuard, TempWorkspace};
use serde::{Deserialize, Serialize};

const UPDATE_ENV: &str = "UPDATE_GOLDEN";
const PIPELINE_FIXTURE: &str = "tests/fixtures/claude_argv/pipeline_session.json";
const FREE_FIXTURE: &str = "tests/fixtures/claude_argv/free_session.json";
const NATIVE_STAGE_FIXTURE: &str = "tests/fixtures/claude_argv/native_stage_session.json";
const HEADLESS_STAGE_FIXTURE: &str = "tests/fixtures/claude_argv/headless_stage_session.json";
const AUTO_MODE: &str = "auto";
const RUN_DIR: &str = "run-dir";
const VAULT_DIR: &str = "vault";
const DEFAULT_MODE: &str = "default";
const DENIED_SHELL_COMMAND: &str = "git push";
const AIDP_BIN_KEY: &str = "AIDP_BIN";
const PATH_KEY: &str = "PATH";
const AIDP_BIN_PLACEHOLDER: &str = "<aidp-bin>";
const PATH_PLACEHOLDER: &str = "<path>";
const PROJECT_DIR_NAME: &str = "project";
const PROJECT_PLACEHOLDER: &str = "<project>";
const ENGINE_V7: &str = "v7";
const ENGINE_PROMPT: &str = "prompt";
const MATRIX_FIXTURE: &str = "tests/fixtures/claude_argv/launch_matrix.json";
const AUTONOMOUS_ENV: &str = "AIDP_AUTONOMOUS";
const ALLOWED_PUSH_BRANCH_ENV: &str = "AIDP_ALLOWED_PUSH_BRANCH";
const RUN_ENV: &str = "AIDP_RUN";
const MCP_CONFIGURATION_ID: &str = "matrix";
const RESUMED_CLAUDE_ID: &str = "11111111-2222-3333-4444-555555555555";
const FIRST_SESSION_INIT: &str = r#"{"type":"system","subtype":"init","session_id":"11111111-2222-3333-4444-555555555555","model":"opus","permissionMode":"default","tools":[]}"#;
const WAIT: std::time::Duration = std::time::Duration::from_secs(5);
const POLL: std::time::Duration = std::time::Duration::from_millis(20);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct RecordedLaunch {
    program: String,
    args: Vec<String>,
    cwd: String,
    piped_stdin: bool,
    piped_stdout: bool,
    piped_stderr: bool,
    envs: BTreeMap<String, String>,
}

struct EmptyChild {
    stdout: Vec<u8>,
}

impl SpawnedChild for EmptyChild {
    fn take_stdout(&mut self) -> Option<Box<dyn Read + Send>> {
        Some(Box::new(Cursor::new(std::mem::take(&mut self.stdout))))
    }
    fn take_stdin(&mut self) -> Option<Box<dyn Write + Send>> {
        Some(Box::new(std::io::sink()))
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

#[derive(Default)]
struct RecordingRunner {
    specs: Mutex<Vec<ProcessSpec>>,
    first_stdout: Mutex<Option<String>>,
}

impl ProcessRunner for RecordingRunner {
    fn output(&self, _spec: &ProcessSpec) -> std::io::Result<std::process::Output> {
        Err(std::io::Error::other("output is not used by sessions"))
    }
    fn spawn(&self, spec: &ProcessSpec) -> std::io::Result<Box<dyn SpawnedChild>> {
        self.specs.lock().unwrap().push(spec.clone());
        let stdout = self.first_stdout.lock().unwrap().take().unwrap_or_default();
        Ok(Box::new(EmptyChild {
            stdout: stdout.into_bytes(),
        }))
    }
}

fn normalize(spec: &ProcessSpec) -> RecordedLaunch {
    let cwd = spec.cwd.clone().unwrap_or_default();
    let cwd = if cwd.ends_with(PROJECT_DIR_NAME) {
        PROJECT_PLACEHOLDER.to_string()
    } else {
        cwd.to_string_lossy().to_string()
    };
    let current_exe = std::env::current_exe()
        .unwrap()
        .to_string_lossy()
        .to_string();
    let envs = spec
        .envs
        .iter()
        .map(|(key, value)| {
            let value = match key.as_str() {
                AIDP_BIN_KEY => AIDP_BIN_PLACEHOLDER.to_string(),
                PATH_KEY => PATH_PLACEHOLDER.to_string(),
                _ if *value == current_exe => AIDP_BIN_PLACEHOLDER.to_string(),
                _ => value.clone(),
            };
            (key.clone(), value)
        })
        .collect();
    RecordedLaunch {
        program: spec.program.clone(),
        args: spec.args.clone(),
        cwd,
        piped_stdin: spec.piped_stdin,
        piped_stdout: spec.piped_stdout,
        piped_stderr: spec.piped_stderr,
        envs,
    }
}

fn record_launch(tag: &str, request: impl FnOnce(String) -> StartRequest) -> RecordedLaunch {
    let current_exe = std::env::current_exe().unwrap();
    let _env = EnvGuard::set(AIDP_BIN_KEY, current_exe.to_str().unwrap());
    let ws = TempWorkspace::new(tag);
    let state_dir = ws.child("state");
    std::fs::create_dir_all(&state_dir).unwrap();
    let project_dir = ws.child(PROJECT_DIR_NAME);
    std::fs::create_dir_all(&project_dir).unwrap();
    let bus = Arc::new(Bus::new());
    let projects = Arc::new(Projects::load(&state_dir));
    let project = projects.add(project_dir.to_str().unwrap());
    let runner = Arc::new(RecordingRunner::default());
    let manager = SessionManager::load_with_runner(&state_dir, bus, projects, runner.clone());
    match manager.start(request(project.id)).unwrap() {
        Launch::Started(_) => {}
        Launch::Queued(_) => panic!("expected an immediate launch"),
    }
    let specs = runner.specs.lock().unwrap();
    assert_eq!(specs.len(), 1);
    normalize(&specs[0])
}

fn assert_matches_fixture(recorded: &RecordedLaunch, fixture: &str) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(fixture);
    if std::env::var(UPDATE_ENV).is_ok() {
        let text = serde_json::to_string_pretty(recorded).unwrap() + "\n";
        std::fs::write(&path, text).unwrap();
    }
    let expected: RecordedLaunch =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(&expected, recorded);
}

fn base_request(project_id: String) -> StartRequest {
    StartRequest {
        project_id,
        ..StartRequest::default()
    }
}

#[test]
fn it_pipeline_session_command_line_is_stable() {
    let recorded = record_launch("claude_argv_pipeline", |project_id| StartRequest {
        engine: Some(ENGINE_V7.to_string()),
        template_id: Some("dev".to_string()),
        target: Some("PIXEL-1".to_string()),
        permission_mode: Some("acceptEdits".to_string()),
        model: Some("opus".to_string()),
        effort: Some("high".to_string()),
        max_budget_usd: Some(5.0),
        auto_approve_gates: Some(vec!["plan".to_string()]),
        ..base_request(project_id)
    });
    assert_matches_fixture(&recorded, PIPELINE_FIXTURE);
}

#[test]
fn it_free_session_command_line_is_stable() {
    let recorded = record_launch("claude_argv_free", |project_id| StartRequest {
        engine: Some(ENGINE_PROMPT.to_string()),
        prompt: Some("hello".to_string()),
        ..base_request(project_id)
    });
    assert_matches_fixture(&recorded, FREE_FIXTURE);
}

#[test]
fn it_native_stage_session_command_line_is_stable() {
    let recorded = record_launch("claude_argv_native_stage", |project_id| StartRequest {
        engine: Some(ENGINE_PROMPT.to_string()),
        prompt: Some("stage prompt".to_string()),
        permission_mode: Some(AUTO_MODE.to_string()),
        add_dirs: vec![PathBuf::from(RUN_DIR)],
        ..base_request(project_id)
    });
    assert_matches_fixture(&recorded, NATIVE_STAGE_FIXTURE);
}

#[test]
fn it_headless_stage_session_command_line_is_stable() {
    let recorded = record_launch("claude_argv_headless_stage", |project_id| StartRequest {
        engine: Some(ENGINE_PROMPT.to_string()),
        prompt: Some("stage prompt".to_string()),
        permission_mode: Some(DEFAULT_MODE.to_string()),
        strict_mcp_config: Some(true),
        denied_shell_commands: vec![DENIED_SHELL_COMMAND.to_string()],
        add_dirs: vec![PathBuf::from(RUN_DIR), PathBuf::from(VAULT_DIR)],
        headless: true,
        ..base_request(project_id)
    });
    assert_matches_fixture(&recorded, HEADLESS_STAGE_FIXTURE);
}

fn prompt_request(project_id: String) -> StartRequest {
    StartRequest {
        engine: Some(ENGINE_PROMPT.to_string()),
        prompt: Some("matrix".to_string()),
        ..base_request(project_id)
    }
}

fn env_request(project_id: String, env: &[(&str, &str)]) -> StartRequest {
    StartRequest {
        env: env
            .iter()
            .map(|(key, value)| (key.to_string(), value.to_string()))
            .collect(),
        ..prompt_request(project_id)
    }
}

fn mode_request(project_id: String, mode: &str, headless: bool) -> StartRequest {
    StartRequest {
        permission_mode: Some(mode.to_string()),
        headless,
        ..prompt_request(project_id)
    }
}

fn recorded_resume() -> RecordedLaunch {
    let current_exe = std::env::current_exe().unwrap();
    let _env = EnvGuard::set(AIDP_BIN_KEY, current_exe.to_str().unwrap());
    let ws = TempWorkspace::new("claude_argv_resume");
    let state_dir = ws.child("state");
    std::fs::create_dir_all(&state_dir).unwrap();
    let project_dir = ws.child(PROJECT_DIR_NAME);
    std::fs::create_dir_all(&project_dir).unwrap();
    let projects = Arc::new(Projects::load(&state_dir));
    let project = projects.add(project_dir.to_str().unwrap());
    let runner = Arc::new(RecordingRunner::default());
    *runner.first_stdout.lock().unwrap() = Some(format!("{FIRST_SESSION_INIT}\n"));
    let manager = SessionManager::load_with_runner(
        &state_dir,
        Arc::new(Bus::new()),
        projects,
        runner.clone(),
    );
    let Launch::Started(first) = manager.start(prompt_request(project.id.clone())).unwrap() else {
        panic!("expected an immediate launch");
    };
    let deadline = std::time::Instant::now() + WAIT;
    while manager
        .get(&first.id)
        .is_none_or(|record| record.claude_session_id.as_deref() != Some(RESUMED_CLAUDE_ID))
    {
        assert!(std::time::Instant::now() < deadline, "no init seen");
        std::thread::sleep(POLL);
    }
    while manager
        .get(&first.id)
        .is_some_and(|record| record.status == crate::models::enums::SessionStatus::Running)
    {
        assert!(
            std::time::Instant::now() < deadline,
            "first session never ended"
        );
        std::thread::sleep(POLL);
    }
    let request = StartRequest {
        resume_from: Some(first.id.clone()),
        ..prompt_request(project.id)
    };
    let Launch::Started(_) = manager.start(request).unwrap() else {
        panic!("expected an immediate launch");
    };
    let specs = runner.specs.lock().unwrap();
    assert_eq!(specs.len(), 2);
    normalize(&specs[1])
}

fn record_with_mcp(tag: &str, request: impl FnOnce(String) -> StartRequest) -> RecordedLaunch {
    let current_exe = std::env::current_exe().unwrap();
    let _env = EnvGuard::set(AIDP_BIN_KEY, current_exe.to_str().unwrap());
    let ws = TempWorkspace::new(tag);
    let state_dir = ws.child("state");
    std::fs::create_dir_all(&state_dir).unwrap();
    let project_dir = ws.child(PROJECT_DIR_NAME);
    std::fs::create_dir_all(&project_dir).unwrap();
    let projects = Arc::new(Projects::load(&state_dir));
    let project = projects.add(project_dir.to_str().unwrap());
    let runner = Arc::new(RecordingRunner::default());
    let manager = SessionManager::load_with_runner(
        &state_dir,
        Arc::new(Bus::new()),
        projects,
        runner.clone(),
    );
    let configuration: aidp_agents::McpConfiguration = serde_json::from_str(include_str!(
        "../../../aidp-provider-claude/tests/fixtures/mcp/configuration.json"
    ))
    .unwrap();
    manager
        .mcp_configurations()
        .upsert(MCP_CONFIGURATION_ID.to_string(), configuration)
        .unwrap();
    let Launch::Started(_) = manager.start(request(project.id)).unwrap() else {
        panic!("expected an immediate launch");
    };
    let specs = runner.specs.lock().unwrap();
    normalize(&specs[0])
}

/// Every launch shape the gateway builds: the argv and the extra environment the runner receives.
#[test]
fn it_launch_matrix_command_lines_are_stable() {
    let mut cases: BTreeMap<String, RecordedLaunch> = BTreeMap::new();
    let mut add = |name: &str, request: Box<dyn FnOnce(String) -> StartRequest>| {
        cases.insert(
            name.to_string(),
            record_launch(&format!("claude_argv_matrix_{name}"), request),
        );
    };
    add("default", Box::new(prompt_request));
    for mode in [
        "default",
        "acceptEdits",
        "bypassPermissions",
        "plan",
        "auto",
        "dontAsk",
    ] {
        add(
            &format!("mode_{mode}"),
            Box::new(move |id| mode_request(id, mode, false)),
        );
    }
    add(
        "headless_default",
        Box::new(|id| mode_request(id, "default", true)),
    );
    add(
        "headless_bypass",
        Box::new(|id| mode_request(id, "bypassPermissions", true)),
    );
    add(
        "autonomous",
        Box::new(|id| env_request(id, &[(AUTONOMOUS_ENV, "1")])),
    );
    add(
        "autonomous_ask_questions",
        Box::new(|id| env_request(id, &[(AUTONOMOUS_ENV, "1"), (RUN_ENV, "run-1")])),
    );
    add(
        "ask_questions_only",
        Box::new(|id| env_request(id, &[(RUN_ENV, "run-1")])),
    );
    add(
        "autonomous_push_branch",
        Box::new(|id| {
            env_request(
                id,
                &[(AUTONOMOUS_ENV, "1"), (ALLOWED_PUSH_BRANCH_ENV, "fix/pr-7")],
            )
        }),
    );
    add(
        "push_branch_interactive",
        Box::new(|id| env_request(id, &[(ALLOWED_PUSH_BRANCH_ENV, "fix/pr-7")])),
    );
    add(
        "tier_effort_budget",
        Box::new(|id| StartRequest {
            model: Some("sonnet".to_string()),
            effort: Some("max".to_string()),
            max_budget_usd: Some(2.5),
            ..prompt_request(id)
        }),
    );
    add(
        "tools_dirs_denies",
        Box::new(|id| StartRequest {
            allowed_tools: vec!["Read".to_string(), "Bash(ls:*)".to_string()],
            add_dirs: vec![PathBuf::from("dir-a"), PathBuf::from("dir-b")],
            denied_shell_commands: vec!["git push".to_string(), "rm".to_string()],
            denied_mcp_tools: BTreeMap::from([
                (
                    "alpha".to_string(),
                    vec!["one".to_string(), "two".to_string()],
                ),
                ("beta".to_string(), vec!["*".to_string()]),
            ]),
            ..prompt_request(id)
        }),
    );
    add(
        "autonomous_with_tools_and_denies",
        Box::new(|id| StartRequest {
            env: BTreeMap::from([(AUTONOMOUS_ENV.to_string(), "1".to_string())]),
            allowed_tools: vec!["Read".to_string()],
            add_dirs: vec![PathBuf::from("dir-a")],
            denied_shell_commands: vec!["git push".to_string()],
            headless: true,
            ..prompt_request(id)
        }),
    );
    add(
        "strict_mcp",
        Box::new(|id| StartRequest {
            strict_mcp_config: Some(true),
            ..prompt_request(id)
        }),
    );
    add(
        "rag_project",
        Box::new(|id| StartRequest {
            rag_project: Some("game".to_string()),
            ..prompt_request(id)
        }),
    );
    cases.insert(
        "mcp_configuration".to_string(),
        record_with_mcp("claude_argv_matrix_mcp", |id| StartRequest {
            mcp_config_id: Some(MCP_CONFIGURATION_ID.to_string()),
            ..prompt_request(id)
        }),
    );
    cases.insert("resume".to_string(), recorded_resume());
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(MATRIX_FIXTURE);
    if std::env::var(UPDATE_ENV).is_ok() {
        std::fs::write(&path, serde_json::to_string_pretty(&cases).unwrap() + "\n").unwrap();
    }
    let expected: BTreeMap<String, RecordedLaunch> =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(expected, cases);
}

/// `providers.claude.program` and `args` launch the agent: the program and the args before the flags.
#[test]
fn it_configured_program_and_args_launch_the_agent() {
    let ws = TempWorkspace::new("claude_argv_entry");
    let state_dir = ws.child("state");
    std::fs::create_dir_all(&state_dir).unwrap();
    let project_dir = ws.child(PROJECT_DIR_NAME);
    std::fs::create_dir_all(&project_dir).unwrap();
    let projects = Arc::new(Projects::load(&state_dir));
    let project = projects.add(project_dir.to_str().unwrap());
    let runner = Arc::new(RecordingRunner::default());
    let config = aidp_agents::ProvidersConfig {
        entries: BTreeMap::from([(
            "claude".to_string(),
            aidp_agents::ProviderEntry {
                program: Some("/opt/wrapper".to_string()),
                args: vec!["--wrapped".to_string()],
                ..Default::default()
            },
        )]),
        ..Default::default()
    };
    let manager = SessionManager::load_with_runner(
        &state_dir,
        Arc::new(Bus::new()),
        projects,
        runner.clone(),
    )
    .with_providers_config(config);
    let Launch::Started(_) = manager.start(prompt_request(project.id)).unwrap() else {
        panic!("expected an immediate launch");
    };
    let specs = runner.specs.lock().unwrap();
    assert_eq!(specs[0].program, "/opt/wrapper");
    assert_eq!(specs[0].args[..2], ["--wrapped", "-p"]);
}
