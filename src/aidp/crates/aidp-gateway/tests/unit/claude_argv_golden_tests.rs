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

const PR_FIX_BRANCH: &str = "fix/pr-7";
const DONT_ASK_MODE: &str = "dontAsk";
const PLAN_MODE: &str = "plan";
const OPUS_TIER: &str = "opus";
const OPUS_MODEL: &str = "claude-opus-test";
const RAG_PROJECT: &str = "game";
const PARENT_BUDGET: f64 = 3.0;
const EXTERNAL_SESSION_ID: &str = "99999999-aaaa-bbbb-cccc-dddddddddddd";
const HOME_ENVS: [&str; 2] = ["HOME", "USERPROFILE"];
const CONFIGURED_PROGRAM: &str = "/opt/wrapper";
const CONFIGURED_ARG: &str = "--wrapped";

fn record_configured(
    tag: &str,
    config: aidp_agents::ProvidersConfig,
    request: impl FnOnce(String) -> StartRequest,
) -> RecordedLaunch {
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
    )
    .with_providers_config(config);
    let Launch::Started(_) = manager.start(request(project.id)).unwrap() else {
        panic!("expected an immediate launch");
    };
    let specs = runner.specs.lock().unwrap();
    normalize(&specs[0])
}

fn claude_entry(entry: aidp_agents::ProviderEntry) -> aidp_agents::ProvidersConfig {
    aidp_agents::ProvidersConfig {
        entries: BTreeMap::from([("claude".to_string(), entry)]),
        ..Default::default()
    }
}

fn external_slug(path: &str) -> String {
    path.chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect()
}

fn recorded_external_resume() -> RecordedLaunch {
    let current_exe = std::env::current_exe().unwrap();
    let home = TempWorkspace::new("claude_argv_external_home");
    let home_path = home.path().to_string_lossy().to_string();
    let _home = EnvGuard::with(&HOME_ENVS.map(|name| (name, Some(home_path.as_str()))));
    let _env = EnvGuard::set(AIDP_BIN_KEY, current_exe.to_str().unwrap());
    let ws = TempWorkspace::new("claude_argv_external");
    let state_dir = ws.child("state");
    std::fs::create_dir_all(&state_dir).unwrap();
    let project_dir = ws.child(PROJECT_DIR_NAME);
    std::fs::create_dir_all(&project_dir).unwrap();
    let projects = Arc::new(Projects::load(&state_dir));
    let project = projects.add(project_dir.to_str().unwrap());
    let transcripts = home
        .path()
        .join(".claude")
        .join("projects")
        .join(external_slug(&project.path));
    std::fs::create_dir_all(&transcripts).unwrap();
    std::fs::write(
        transcripts.join(format!("{EXTERNAL_SESSION_ID}.jsonl")),
        format!(
            "{{\"type\":\"user\",\"isSidechain\":false,\"cwd\":{},\"entrypoint\":\"cli\",\"timestamp\":\"2026-01-02T03:04:05Z\",\"message\":{{\"role\":\"user\",\"content\":\"first\"}}}}\n",
            serde_json::to_string(&project.path).unwrap()
        ),
    )
    .unwrap();
    let runner = Arc::new(RecordingRunner::default());
    let manager = SessionManager::load_with_runner(
        &state_dir,
        Arc::new(Bus::new()),
        projects,
        runner.clone(),
    );
    let request = StartRequest {
        external: Some(true),
        resume_from: Some(EXTERNAL_SESSION_ID.to_string()),
        ..prompt_request(project.id)
    };
    let Launch::Started(_) = manager.start(request).unwrap() else {
        panic!("expected an immediate launch");
    };
    let specs = runner.specs.lock().unwrap();
    normalize(&specs[0])
}

fn recorded_context_from() -> RecordedLaunch {
    let current_exe = std::env::current_exe().unwrap();
    let _env = EnvGuard::set(AIDP_BIN_KEY, current_exe.to_str().unwrap());
    let ws = TempWorkspace::new("claude_argv_context_from");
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
    let Launch::Started(first) = manager
        .start(StartRequest {
            max_budget_usd: Some(PARENT_BUDGET),
            ..prompt_request(project.id.clone())
        })
        .unwrap()
    else {
        panic!("expected an immediate launch");
    };
    let deadline = std::time::Instant::now() + WAIT;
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
    let Launch::Started(_) = manager
        .start(StartRequest {
            context_from: Some(first.id.clone()),
            ..prompt_request(project.id)
        })
        .unwrap()
    else {
        panic!("expected an immediate launch");
    };
    let specs = runner.specs.lock().unwrap();
    assert_eq!(specs.len(), 2);
    normalize(&specs[1])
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
    add(
        "headless_plan",
        Box::new(|id| mode_request(id, PLAN_MODE, true)),
    );
    cases.insert(
        "mcp_configuration".to_string(),
        record_with_mcp("claude_argv_matrix_mcp", |id| StartRequest {
            mcp_config_id: Some(MCP_CONFIGURATION_ID.to_string()),
            ..prompt_request(id)
        }),
    );
    cases.insert("resume".to_string(), recorded_resume());
    cases.insert(
        "pr_fix".to_string(),
        record_launch("claude_argv_matrix_pr_fix", |id| StartRequest {
            env: BTreeMap::from([
                (AUTONOMOUS_ENV.to_string(), "1".to_string()),
                (
                    ALLOWED_PUSH_BRANCH_ENV.to_string(),
                    PR_FIX_BRANCH.to_string(),
                ),
            ]),
            permission_mode: Some(DONT_ASK_MODE.to_string()),
            allowed_tools: crate::pr_fix::allowed_tools(),
            ..prompt_request(id)
        }),
    );
    cases.insert(
        "tier_with_models_override".to_string(),
        record_configured(
            "claude_argv_matrix_tier",
            claude_entry(aidp_agents::ProviderEntry {
                models: BTreeMap::from([(OPUS_TIER.to_string(), OPUS_MODEL.to_string())]),
                ..Default::default()
            }),
            |id| StartRequest {
                model: Some(OPUS_TIER.to_string()),
                ..prompt_request(id)
            },
        ),
    );
    cases.insert(
        "configured_program".to_string(),
        record_configured(
            "claude_argv_matrix_program",
            claude_entry(aidp_agents::ProviderEntry {
                program: Some(CONFIGURED_PROGRAM.to_string()),
                ..Default::default()
            }),
            prompt_request,
        ),
    );
    cases.insert(
        "configured_args".to_string(),
        record_configured(
            "claude_argv_matrix_args",
            claude_entry(aidp_agents::ProviderEntry {
                args: vec![CONFIGURED_ARG.to_string()],
                ..Default::default()
            }),
            prompt_request,
        ),
    );
    cases.insert(
        "rag_project_with_user_mcp".to_string(),
        record_with_mcp("claude_argv_matrix_rag_mcp", |id| StartRequest {
            mcp_config_id: Some(MCP_CONFIGURATION_ID.to_string()),
            rag_project: Some(RAG_PROJECT.to_string()),
            ..prompt_request(id)
        }),
    );
    cases.insert("resume_external".to_string(), recorded_external_resume());
    cases.insert("context_from_budget".to_string(), recorded_context_from());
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

const HEAD_PUSH_COMMAND: &str = "git push origin fix/pr-7";
const OTHER_PUSH_COMMAND: &str = "git push origin other";
const BASH_RULE_OPEN: &str = "Bash(";
const BASH_RULE_CLOSE: &str = ")";
const RULE_WILDCARD: &str = "*";
const ALLOWED_TOOLS_FLAG: &str = "--allowedTools";
const FLAG_PREFIX: &str = "--";

/// Whether an allow rule `Bash(<prefix>*)` or `Bash(<command>)` covers `command`.
fn rule_permits(rule: &str, command: &str) -> bool {
    let Some(body) = rule
        .strip_prefix(BASH_RULE_OPEN)
        .and_then(|rest| rest.strip_suffix(BASH_RULE_CLOSE))
    else {
        return false;
    };
    match body.strip_suffix(RULE_WILDCARD) {
        Some(prefix) => command.starts_with(prefix),
        None => body == command,
    }
}

/// The rules of every `--allowedTools` group of `args`, one list per group.
fn allowed_tool_groups(args: &[String]) -> Vec<Vec<&str>> {
    let mut groups = Vec::new();
    let mut remaining = args.iter().map(String::as_str);
    while remaining.any(|argument| argument == ALLOWED_TOOLS_FLAG) {
        let group: Vec<&str> = remaining
            .clone()
            .take_while(|argument| !argument.starts_with(FLAG_PREFIX))
            .collect();
        remaining.nth(group.len().saturating_sub(1));
        groups.push(group);
    }
    groups
}

/// A PR fix launch lets the session push its head branch, in every allowed-tools group, and no other.
#[test]
fn it_pr_fix_allow_list_permits_the_head_branch_push_and_refuses_another_branch() {
    let recorded = record_launch("claude_argv_pr_fix_allow", |id| StartRequest {
        env: BTreeMap::from([
            (AUTONOMOUS_ENV.to_string(), "1".to_string()),
            (
                ALLOWED_PUSH_BRANCH_ENV.to_string(),
                PR_FIX_BRANCH.to_string(),
            ),
        ]),
        permission_mode: Some(DONT_ASK_MODE.to_string()),
        allowed_tools: crate::pr_fix::allowed_tools(),
        ..prompt_request(id)
    });
    let groups = allowed_tool_groups(&recorded.args);
    assert_eq!(groups.len(), 2, "{:?}", recorded.args);
    for group in groups {
        assert!(group
            .iter()
            .any(|rule| rule_permits(rule, HEAD_PUSH_COMMAND)));
        assert!(!group
            .iter()
            .any(|rule| rule_permits(rule, OTHER_PUSH_COMMAND)));
    }
}
