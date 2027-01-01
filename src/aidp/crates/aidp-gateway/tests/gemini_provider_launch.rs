//! A provider entry declaring the gemini runner launches sessions on the Gemini CLI: its argv, its
//! environment, the prompt on stdin, the session record, the follow-ups and the failure paths.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use aidp_agents::models::enums::session_event_kind::SessionEventKind;
use aidp_agents::ProvidersConfig;
use aidp_gateway::bus::Bus;
use aidp_gateway::models::enums::SessionStatus;
use aidp_gateway::projects::Projects;
use aidp_gateway::sessions::{Launch, SessionManager, SessionRecord, StartRequest};
use aidp_testkit::scripted_runner::ScriptedRunner;
use aidp_testkit::{fixtures, EnvGuard, TempWorkspace};

const PROVIDERS: &str = include_str!("fixtures/gemini_provider/providers.json");
const PROVIDERS_UNENFORCED: &str =
    include_str!("fixtures/gemini_provider/providers_unenforced.json");
const COMPLETED: &str =
    include_str!("../../aidp-provider-gemini/tests/fixtures/gemini/success.jsonl");
const RESULT_ERROR: &str =
    include_str!("../../aidp-provider-gemini/tests/fixtures/gemini/result_error.jsonl");
const GEMINI_PROVIDER: &str = "gemini";
const GEMINI_BIN_ENV: &str = "AIDP_GEMINI_BIN";
const GEMINI_BINARY: &str = "gemini-stub";
const AUTONOMOUS_ENV: &str = "AIDP_AUTONOMOUS";
const AUTONOMOUS_ENABLED: &str = "1";
const UNENFORCED_RULES_KEY: &str = "unenforced_rules";
const AUTONOMOUS_RULE: &str = "autonomous deny list";
const ENV_KEY: &str = "GOOGLE_GENAI_USE_GCA";
const ENV_VALUE: &str = "true";
const MODEL_TIER: &str = "sonnet";
const MAPPED_MODEL: &str = "pro";
const PERMISSION_MODE: &str = "bypass";
const APPROVAL_MODE: &str = "yolo";
const PROVIDER_SESSION_ID: &str = "6f1d1b52-0f34-4c63-9a57-1d2a3c4b5e60";
const PROMPT_ENGINE: &str = "prompt";
const PROMPT: &str = "hello from the gemini test";
const FOLLOW_UP: &str = "and the folders?";
const AUTHENTICATION_EXIT_CODE: i32 = 41;
const AUTHENTICATION_MESSAGE: &str = "Gemini CLI is not authenticated";
const QUOTA_MESSAGE: &str = "Quota exceeded for this model";
const STATE_DIRECTORY: &str = "state";
const PROJECT_DIRECTORY: &str = "project";
const HOME_DIRECTORY: &str = "home";
const SKILL_ROOT_ENV: &str = "AIDP_SKILL_ROOT";
const VAULT_ENV: &str = "AIDP_VAULT";
const HOME_ENV: &str = "HOME";
const USERPROFILE_ENV: &str = "USERPROFILE";
const VAULT_DISABLED: &str = "off";
const WAIT: Duration = Duration::from_secs(5);
const POLL: Duration = Duration::from_millis(20);

struct Stack {
    manager: Arc<SessionManager>,
    runner: Arc<ScriptedRunner>,
    project_id: String,
    binary: std::path::PathBuf,
    _workspace: TempWorkspace,
    _environment: EnvGuard,
}

fn stack(tag: &str, runner: ScriptedRunner) -> Stack {
    stack_with(tag, runner, PROVIDERS)
}

fn stack_with(tag: &str, runner: ScriptedRunner, providers: &str) -> Stack {
    let workspace = TempWorkspace::new(tag);
    let state_directory = workspace.child(STATE_DIRECTORY);
    let project_directory = workspace.child(PROJECT_DIRECTORY);
    let home = workspace.child(HOME_DIRECTORY);
    for directory in [&state_directory, &project_directory, &home] {
        std::fs::create_dir_all(directory).unwrap();
    }
    let binary = workspace.child(GEMINI_BINARY);
    std::fs::write(&binary, "").unwrap();
    let skill = fixtures::skill_root();
    let environment = EnvGuard::with(&[
        (SKILL_ROOT_ENV, Some(skill.to_str().unwrap())),
        (VAULT_ENV, Some(VAULT_DISABLED)),
        (HOME_ENV, Some(home.to_str().unwrap())),
        (USERPROFILE_ENV, Some(home.to_str().unwrap())),
        (GEMINI_BIN_ENV, Some(binary.to_str().unwrap())),
    ]);
    let projects = Arc::new(Projects::load(&state_directory));
    let project = projects.add(project_directory.to_str().unwrap());
    let runner = Arc::new(runner);
    let config = ProvidersConfig::from_config_json(&serde_json::json!({
        "providers": serde_json::from_str::<serde_json::Value>(providers).unwrap()
    }))
    .unwrap();
    let manager = SessionManager::load_with_runner(
        &state_directory,
        Arc::new(Bus::new()),
        projects,
        runner.clone(),
    )
    .with_providers_config(config);
    Stack {
        manager,
        runner,
        project_id: project.id,
        binary,
        _workspace: workspace,
        _environment: environment,
    }
}

fn request(project_id: &str) -> StartRequest {
    StartRequest {
        project_id: project_id.to_string(),
        engine: Some(PROMPT_ENGINE.to_string()),
        prompt: Some(PROMPT.to_string()),
        model: Some(MODEL_TIER.to_string()),
        provider: Some(GEMINI_PROVIDER.to_string()),
        permission_mode: Some(PERMISSION_MODE.to_string()),
        ..StartRequest::default()
    }
}

fn autonomous_request(project_id: &str) -> StartRequest {
    StartRequest {
        env: BTreeMap::from([(AUTONOMOUS_ENV.to_string(), AUTONOMOUS_ENABLED.to_string())]),
        ..request(project_id)
    }
}

fn wait_until(stack: &Stack, id: &str, done: impl Fn(&SessionRecord) -> bool) -> SessionRecord {
    let deadline = Instant::now() + WAIT;
    loop {
        let session = stack.manager.get(id).expect("session is stored");
        if done(&session) {
            return session;
        }
        assert!(Instant::now() < deadline, "timed out: {session:?}");
        std::thread::sleep(POLL);
    }
}

fn run_request_to_end(stack: &Stack, request: StartRequest) -> SessionRecord {
    let Launch::Started(record) = stack.manager.start(request).unwrap() else {
        panic!("session must start");
    };
    wait_until(stack, &record.id, |session| {
        session.status != SessionStatus::Running
    })
}

fn run_to_end(stack: &Stack) -> SessionRecord {
    run_request_to_end(stack, request(&stack.project_id))
}

fn event_kinds(stack: &Stack, id: &str) -> Vec<String> {
    stack
        .manager
        .events(id)
        .iter()
        .filter_map(|event| event["kind"].as_str().map(str::to_string))
        .collect()
}

/// Port of THEIRS `gemini_runner_launches_the_gemini_cli_and_the_session_completes`.
#[test]
fn gemini_runner_launches_the_gemini_cli_and_the_session_completes() {
    let stack = stack("gemini_launch", ScriptedRunner::spawn_only(COMPLETED));
    let session = run_to_end(&stack);
    assert_eq!(session.status, SessionStatus::Done);
    assert_eq!(session.provider.as_deref(), Some(GEMINI_PROVIDER));
    assert_eq!(
        session.provider_session_id.as_deref(),
        Some(PROVIDER_SESSION_ID)
    );
    assert_eq!(session.turns, 1);
    assert_eq!(session.last_text.as_deref(), Some("One file: README.md."));
    let usage = session.usage.expect("the result carries usage");
    assert_eq!((usage.input, usage.output, usage.cache_read), (100, 30, 20));
    assert_eq!(session.cost_usd, None);

    let processes = stack.runner.specs();
    assert_eq!(processes.len(), 1);
    assert_eq!(processes[0].program, stack.binary.to_string_lossy());
    assert!(processes[0].exact_program && processes[0].owned_process_group);
    assert_eq!(
        processes[0].args,
        [
            "--output-format",
            "stream-json",
            "--approval-mode",
            APPROVAL_MODE,
            "--model",
            MAPPED_MODEL
        ]
    );
    assert_eq!(
        processes[0].envs.get(ENV_KEY).map(String::as_str),
        Some(ENV_VALUE)
    );
    assert!(processes[0].piped_stdin);
    let prompt = String::from_utf8(stack.runner.stdin.0.lock().unwrap().clone()).unwrap();
    assert!(prompt.contains(PROMPT), "{prompt}");
}

/// Port of THEIRS `session_events_show_text_tools_and_the_turn_end`.
#[test]
fn session_events_show_text_tools_and_the_turn_end() {
    let stack = stack("gemini_events", ScriptedRunner::spawn_only(COMPLETED));
    let session = run_to_end(&stack);
    let kinds = event_kinds(&stack, &session.id);
    for kind in [
        SessionEventKind::Text,
        SessionEventKind::ToolUse,
        SessionEventKind::ToolResult,
        SessionEventKind::TurnEnd,
    ] {
        assert!(
            kinds.iter().any(|known| known == kind.as_str()),
            "{kind:?}: {kinds:?}"
        );
    }
}

/// Port of THEIRS `a_result_with_status_error_fails_the_session_with_the_message`.
#[test]
fn a_result_with_status_error_fails_the_session_with_the_message() {
    let stack = stack(
        "gemini_result_error",
        ScriptedRunner::spawn_only(RESULT_ERROR),
    );
    let session = run_to_end(&stack);
    assert_eq!(session.status, SessionStatus::Failed);
    assert_eq!(session.last_text.as_deref(), Some(QUOTA_MESSAGE));
}

/// Port of THEIRS `exit_41_fails_the_session_as_not_authenticated`.
#[test]
fn exit_41_fails_the_session_as_not_authenticated() {
    let runner = ScriptedRunner::spawn_only("").exiting(AUTHENTICATION_EXIT_CODE);
    let stack = stack("gemini_authentication", runner);
    let session = run_to_end(&stack);
    assert_eq!(session.status, SessionStatus::Failed);
    assert_eq!(session.exit_code, Some(AUTHENTICATION_EXIT_CODE));
    assert!(
        session
            .last_text
            .as_deref()
            .is_some_and(|text| text.starts_with(AUTHENTICATION_MESSAGE)),
        "{:?}",
        session.last_text
    );
}

/// Port of THEIRS `an_autonomous_launch_on_gemini_is_refused_naming_the_rules_and_the_opt_in`.
#[test]
fn an_autonomous_launch_on_gemini_is_refused_naming_the_rules_and_the_opt_in() {
    let stack = stack(
        "gemini_unenforced_refused",
        ScriptedRunner::spawn_only(COMPLETED),
    );
    let error = stack
        .manager
        .start(autonomous_request(&stack.project_id))
        .err()
        .expect("the launch is refused")
        .to_string();
    assert!(error.contains(AUTONOMOUS_RULE), "{error}");
    assert!(error.contains(UNENFORCED_RULES_KEY), "{error}");
    assert!(stack.runner.specs().is_empty());
}

/// Port of THEIRS `the_opt_in_runs_an_autonomous_launch_and_logs_the_rules_it_does_not_enforce`,
/// onto the session record: the rules are session warnings.
#[test]
fn the_opt_in_runs_an_autonomous_launch_and_records_the_rules_it_does_not_enforce() {
    let stack = stack_with(
        "gemini_unenforced_allowed",
        ScriptedRunner::spawn_only(COMPLETED),
        PROVIDERS_UNENFORCED,
    );
    let session = run_request_to_end(&stack, autonomous_request(&stack.project_id));
    assert_eq!(session.status, SessionStatus::Done);
    assert_eq!(stack.runner.specs().len(), 1);
    assert_eq!(session.warnings.len(), 1, "{:?}", session.warnings);
    assert!(session.warnings[0].contains(AUTONOMOUS_RULE));
}

/// New: a UI session stays running between two turns, a reply starts a new process that resumes the
/// provider session, turns and usage accumulate on the one record, and a cancel ends it.
#[test]
fn an_interactive_session_continues_through_the_provider_session_id() {
    let stack = stack("gemini_follow_up", ScriptedRunner::spawn_only(COMPLETED));
    let Launch::Started(record) = stack
        .manager
        .start(StartRequest {
            auto_close: Some(false),
            ..request(&stack.project_id)
        })
        .unwrap()
    else {
        panic!("session must start");
    };
    wait_until(&stack, &record.id, |session| {
        session.turns == 1 && session.status == SessionStatus::Idle
    });
    stack
        .manager
        .reply(&record.id, &serde_json::json!({ "text": FOLLOW_UP }))
        .unwrap();
    let session = wait_until(&stack, &record.id, |session| {
        session.turns == 2 && session.status == SessionStatus::Idle
    });
    assert_eq!(session.status, SessionStatus::Idle);
    let usage = session.usage.expect("usage accumulates");
    assert_eq!((usage.input, usage.output), (200, 60));
    {
        let processes = stack.runner.specs();
        assert_eq!(processes.len(), 2);
        let resume = processes[1]
            .args
            .iter()
            .position(|argument| argument == "--resume")
            .expect("the second process resumes");
        assert_eq!(processes[1].args[resume + 1], PROVIDER_SESSION_ID);
    }
    stack.manager.cancel(&record.id).unwrap();
    wait_until(&stack, &record.id, |session| {
        session.status == SessionStatus::Cancelled
    });
}

/// New: a session resumed from a finished one starts its first process on `--resume <id>`.
#[test]
fn a_resumed_session_passes_the_stored_provider_session_id() {
    let stack = stack("gemini_resume", ScriptedRunner::spawn_only(COMPLETED));
    let parent = run_to_end(&stack);
    assert_eq!(parent.status, SessionStatus::Done);
    let child = run_request_to_end(
        &stack,
        StartRequest {
            resume_from: Some(parent.id.clone()),
            ..request(&stack.project_id)
        },
    );
    assert_eq!(child.status, SessionStatus::Done);
    let processes = stack.runner.specs();
    let args = &processes[processes.len() - 1].args;
    let resume = args
        .iter()
        .position(|argument| argument == "--resume")
        .unwrap();
    assert_eq!(args[resume + 1], PROVIDER_SESSION_ID);
}

/// New: the executable a launch runs is the one the diagnostics probe, a `.cmd` shim included.
#[test]
fn the_doctor_probes_the_executable_a_launch_runs() {
    let workspace = TempWorkspace::new("gemini_executable");
    let shim = workspace.child("gemini.cmd");
    std::fs::write(&shim, "").unwrap();
    let _environment = EnvGuard::set(GEMINI_BIN_ENV, shim.to_str().unwrap());
    let config = ProvidersConfig::from_config_json(&serde_json::json!({
        "providers": serde_json::from_str::<serde_json::Value>(PROVIDERS).unwrap()
    }))
    .unwrap();
    assert_eq!(
        aidp_gateway::builtin_providers::provider_executable(&config, GEMINI_PROVIDER, "gemini"),
        Some(shim)
    );
}

fn native_stage_request(project_id: &str) -> StartRequest {
    StartRequest {
        origin: Some(aidp_gateway::sessions::Origin {
            kind: "run".to_string(),
            r#ref: Some("run-1".to_string()),
            label: Some("plan".to_string()),
        }),
        env: BTreeMap::from([("AIDP_RUN".to_string(), "run-1".to_string())]),
        rag_project: Some(PROJECT_DIRECTORY.to_string()),
        max_budget_usd: Some(5.0),
        ..request(project_id)
    }
}

/// New: a native stage launch (run origin, `rag` project, spend cap) is refused up front, with
/// no session record and no process, when the entry does not allow unenforced rules.
#[test]
fn a_stage_launch_with_a_budget_cap_is_refused_before_any_record_exists() {
    let stack = stack(
        "gemini_stage_refused",
        ScriptedRunner::spawn_only(COMPLETED),
    );
    let error = stack
        .manager
        .start(native_stage_request(&stack.project_id))
        .err()
        .expect("the launch is refused")
        .to_string();
    assert!(error.contains("max_budget_usd"), "{error}");
    assert!(stack.manager.list(None, None, 10).is_empty());
    assert!(stack.manager.queue_list(None).is_empty());
    assert!(stack.runner.specs().is_empty());
}

/// New: under the opt-in the same stage launch runs, and the rules it skips, the spend cap and
/// the dropped `rag` server, are warnings on the session record.
#[test]
fn a_stage_launch_records_every_skipped_rule_as_a_session_warning() {
    let stack = stack_with(
        "gemini_stage_warned",
        ScriptedRunner::spawn_only(COMPLETED),
        PROVIDERS_UNENFORCED,
    );
    let session = run_request_to_end(&stack, native_stage_request(&stack.project_id));
    assert_eq!(session.status, SessionStatus::Done);
    assert!(
        session
            .warnings
            .iter()
            .any(|warning| warning.contains("max_budget_usd")),
        "{:?}",
        session.warnings
    );
    assert!(
        session
            .warnings
            .iter()
            .any(|warning| warning.contains("`rag`")),
        "{:?}",
        session.warnings
    );
}

/// New: the `rag` server the gateway adds never makes Gemini refuse a launch: it runs without the
/// server and says so; the allow rule of its tool is not an allowlist restriction either.
#[test]
fn a_rag_launch_runs_without_the_rag_server_and_warns() {
    let stack = stack("gemini_rag", ScriptedRunner::spawn_only(COMPLETED));
    let session = run_request_to_end(
        &stack,
        StartRequest {
            rag_project: Some(PROJECT_DIRECTORY.to_string()),
            ..request(&stack.project_id)
        },
    );
    assert_eq!(session.status, SessionStatus::Done);
    assert_eq!(session.warnings.len(), 1, "{:?}", session.warnings);
    assert!(session.warnings[0].contains("`rag`"));
}

/// New: what the user asked for and Gemini cannot take (`strict_mcp_config`) is refused before a
/// record or a queue row exists, even when the lane is busy and the launch would have been queued:
/// the full spec is validated, not a partial one.
#[test]
fn a_strict_mcp_launch_is_refused_before_it_is_queued() {
    let stack = stack("gemini_strict", ScriptedRunner::spawn_only(COMPLETED));
    let Launch::Started(running) = stack
        .manager
        .start(StartRequest {
            auto_close: Some(false),
            ..request(&stack.project_id)
        })
        .unwrap()
    else {
        panic!("the first session must start");
    };
    let error = stack
        .manager
        .start(StartRequest {
            limits: aidp_gateway::models::mcp_launch_limits::McpLaunchLimits {
                strict_mcp_config: Some(true),
                ..Default::default()
            },
            ..request(&stack.project_id)
        })
        .err()
        .expect("the launch is refused, not queued")
        .to_string();
    assert!(error.contains("MCP"), "{error}");
    assert!(stack.manager.queue_list(None).is_empty());
    assert_eq!(stack.manager.list(None, None, 10).len(), 1);
    stack.manager.cancel(&running.id).unwrap();
}

/// New: `auto` on an explicit Gemini launch is refused naming `bypass`, and runs as `yolo` with a
/// warning under the opt-in.
#[test]
fn the_auto_mode_needs_the_opt_in_on_gemini() {
    let asked = |stack: &Stack| StartRequest {
        permission_mode: Some("auto".to_string()),
        ..request(&stack.project_id)
    };
    let refused = stack("gemini_auto_refused", ScriptedRunner::spawn_only(COMPLETED));
    let error = refused
        .manager
        .start(asked(&refused))
        .err()
        .expect("the launch is refused")
        .to_string();
    assert!(error.contains("bypass"), "{error}");
    let allowed = stack_with(
        "gemini_auto_allowed",
        ScriptedRunner::spawn_only(COMPLETED),
        PROVIDERS_UNENFORCED,
    );
    let session = run_request_to_end(&allowed, asked(&allowed));
    assert_eq!(session.status, SessionStatus::Done);
    assert!(session.warnings[0].contains("`auto`"));
    assert!(allowed.runner.specs()[0]
        .args
        .contains(&APPROVAL_MODE.to_string()));
}
