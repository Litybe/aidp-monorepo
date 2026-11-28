//! A provider entry declaring the gemini runner launches sessions on the Gemini CLI: its argv,
//! its environment, the prompt on stdin, the session record and the failure paths.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use aidp_agents::ProvidersConfig;
use aidp_gateway::bus::Bus;
use aidp_gateway::models::enums::{SessionEventKind, SessionStatus};
use aidp_gateway::projects::Projects;
use aidp_gateway::sessions::{Launch, SessionManager, SessionRecord, StartRequest};
use aidp_testkit::{fixtures, EnvGuard, TempWorkspace};

use crate::common_scripted::scripted_runner::ScriptedRunner;

const PROVIDERS: &str = include_str!("fixtures/gemini_provider/providers.json");
const PROVIDERS_UNENFORCED: &str =
    include_str!("fixtures/gemini_provider/providers_unenforced.json");
const COMPLETED: &str = include_str!("fixtures/gemini/success.jsonl");
const RESULT_ERROR: &str = include_str!("fixtures/gemini/result_error.jsonl");
const GEMINI_PROVIDER: &str = "gemini";
const GEMINI_PROGRAM: &str = "gemini";
const AUTONOMOUS_ENV: &str = "AIDP_AUTONOMOUS";
const AUTONOMOUS_ENABLED: &str = "1";
const UNENFORCED_RULES_KEY: &str = "unenforced_rules";
const DENIED_RULE: &str = "Bash(git push --force*)";
const WARNING_TEXT: &str = "does not enforce these rules";
const ENV_KEY: &str = "GOOGLE_GENAI_USE_GCA";
const ENV_VALUE: &str = "true";
const MODEL_TIER: &str = "sonnet";
const MAPPED_MODEL: &str = "pro";
const PERMISSION_MODE: &str = "bypassPermissions";
const APPROVAL_MODE: &str = "yolo";
const PROVIDER_SESSION_ID: &str = "6f1d1b52-0f34-4c63-9a57-1d2a3c4b5e60";
const PROMPT_ENGINE: &str = "prompt";
const PROMPT: &str = "hello from the gemini test";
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
    let skill = fixtures::skill_root();
    let environment = EnvGuard::with(&[
        (SKILL_ROOT_ENV, Some(skill.to_str().unwrap())),
        (VAULT_ENV, Some(VAULT_DISABLED)),
        (HOME_ENV, Some(home.to_str().unwrap())),
        (USERPROFILE_ENV, Some(home.to_str().unwrap())),
    ]);
    let projects = Arc::new(Projects::load(&state_directory));
    let project = projects.add(project_directory.to_str().unwrap());
    let runner = Arc::new(runner);
    let config: ProvidersConfig = serde_json::from_str(providers).unwrap();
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

fn run_to_end(stack: &Stack) -> SessionRecord {
    run_request_to_end(stack, request(&stack.project_id))
}

fn run_request_to_end(stack: &Stack, request: StartRequest) -> SessionRecord {
    let Launch::Started(record) = stack.manager.start(request).unwrap() else {
        panic!("session must start");
    };
    let deadline = Instant::now() + WAIT;
    loop {
        let session = stack.manager.get(&record.id).expect("session is stored");
        if session.status != SessionStatus::Running {
            return session;
        }
        assert!(Instant::now() < deadline, "timed out waiting for the end");
        std::thread::sleep(POLL);
    }
}

#[test]
fn gemini_runner_launches_the_gemini_cli_and_the_session_completes() {
    let stack = stack("gemini_launch", ScriptedRunner::new(COMPLETED));
    let session = run_to_end(&stack);
    assert_eq!(session.status, SessionStatus::Done);
    assert_eq!(session.provider.as_deref(), Some(GEMINI_PROVIDER));
    assert_eq!(
        session.provider_session_id.as_deref(),
        Some(PROVIDER_SESSION_ID)
    );
    assert_eq!(session.claude_session_id, None);
    let published = serde_json::to_value(&session).unwrap();
    assert_eq!(published["providerSessionId"], PROVIDER_SESSION_ID);
    assert!(published.get("claudeSessionId").is_none());
    assert_eq!(session.turns, 1);
    assert_eq!(session.last_text.as_deref(), Some("One file: README.md."));
    let usage = session.usage.expect("the result carries usage");
    assert_eq!((usage.input, usage.output, usage.cache_read), (100, 30, 20));

    let processes = stack.runner.specs.lock().unwrap();
    assert_eq!(processes.len(), 1);
    assert_eq!(processes[0].program, GEMINI_PROGRAM);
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

#[test]
fn session_events_show_text_tools_and_the_turn_end() {
    let stack = stack("gemini_events", ScriptedRunner::new(COMPLETED));
    let session = run_to_end(&stack);
    let kinds: Vec<String> = stack
        .manager
        .events(&session.id)
        .iter()
        .filter_map(|event| event["kind"].as_str().map(str::to_string))
        .collect();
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

#[test]
fn a_result_with_status_error_fails_the_session_with_the_message() {
    let stack = stack("gemini_result_error", ScriptedRunner::new(RESULT_ERROR));
    let session = run_to_end(&stack);
    assert_eq!(session.status, SessionStatus::Failed);
    assert_eq!(session.last_text.as_deref(), Some(QUOTA_MESSAGE));
}

#[test]
fn exit_41_fails_the_session_as_not_authenticated() {
    let runner = ScriptedRunner::new("").failing(AUTHENTICATION_EXIT_CODE, "please log in");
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

#[test]
fn an_autonomous_launch_on_gemini_is_refused_naming_the_rules_and_the_opt_in() {
    let stack = stack("gemini_unenforced_refused", ScriptedRunner::new(COMPLETED));
    let error = stack
        .manager
        .start(autonomous_request(&stack.project_id))
        .err()
        .expect("the launch is refused")
        .to_string();
    assert!(error.contains(DENIED_RULE), "{error}");
    assert!(error.contains(UNENFORCED_RULES_KEY), "{error}");
    assert!(stack.runner.specs.lock().unwrap().is_empty());
}

#[test]
fn the_opt_in_runs_an_autonomous_launch_and_logs_the_rules_it_does_not_enforce() {
    let stack = stack_with(
        "gemini_unenforced_allowed",
        ScriptedRunner::new(COMPLETED),
        PROVIDERS_UNENFORCED,
    );
    let session = run_request_to_end(&stack, autonomous_request(&stack.project_id));
    assert_eq!(session.status, SessionStatus::Done);
    assert_eq!(stack.runner.specs.lock().unwrap().len(), 1);
    let warnings: Vec<String> = stack
        .manager
        .events(&session.id)
        .iter()
        .filter(|event| event["kind"] == SessionEventKind::Log.as_str())
        .filter_map(|event| event["text"].as_str().map(str::to_string))
        .filter(|text| text.contains(WARNING_TEXT))
        .collect();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].contains(DENIED_RULE), "{}", warnings[0]);
}
