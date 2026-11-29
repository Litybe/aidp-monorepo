//! A configured alias of the claude runner launches with its own environment, credentials and
//! model mapping, under its own id; the secret it reads from the daemon never leaves the process.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use aidp_agents::ProvidersConfig;
use aidp_gateway::bus::Bus;
use aidp_gateway::models::enums::SessionStatus;
use aidp_gateway::projects::Projects;
use aidp_gateway::sessions::{Launch, SessionManager, SessionRecord, StartRequest};
use aidp_testkit::{fixtures, EnvGuard, TempWorkspace};

use crate::common_scripted::scripted_runner::ScriptedRunner;

const PROVIDERS: &str = include_str!("fixtures/provider_alias/providers.json");
const CLAUDE_COMPLETED: &str = include_str!("fixtures/claude_session.jsonl");
const ALIAS_PROVIDER: &str = "free";
const LITERAL_PROVIDER: &str = "literal";
const MODELS_ONLY_PROVIDER: &str = "models_only";
const UNIMPLEMENTED_PROVIDER: &str = "other";
const BUILTIN_PROVIDER: &str = "claude";
const BASE_URL_KEY: &str = "ANTHROPIC_BASE_URL";
const BASE_URL_VALUE: &str = "http://127.0.0.1:4000";
const TOKEN_KEY: &str = "ANTHROPIC_AUTH_TOKEN";
const API_KEY_KEY: &str = "ANTHROPIC_API_KEY";
const SOURCE_KEY: &str = "FREE_LLM_KEY";
const SECRET: &str = "sk-free-router-secret-7f3a";
const LITERAL_SECRET: &str = "literal-secret-value";
const HOST_AUTH_KEYS: [&str; 6] = [
    "CLAUDE_CODE_OAUTH_TOKEN",
    "CLAUDE_CODE_SDK_HAS_HOST_AUTH_REFRESH",
    "CLAUDE_CODE_ACCOUNT_UUID",
    "CLAUDE_CODE_ORGANIZATION_UUID",
    "CLAUDE_CODE_USER_EMAIL",
    "CLAUDE_CODE_ENTRYPOINT",
];
const MODEL_TIER: &str = "sonnet";
const MODEL_FLAG: &str = "--model";
const MAPPED_MODEL: &str = "auto:coding";
const PROMPT_ENGINE: &str = "prompt";
const PROMPT: &str = "hello from the alias test";
const SKILL_ROOT_ENV: &str = "AIDP_SKILL_ROOT";
const VAULT_ENV: &str = "AIDP_VAULT";
const ALLOW_API_KEY_ENV: &str = "AIDP_ALLOW_API_KEY";
const VAULT_DISABLED: &str = "off";
const HOME_ENVS: [&str; 2] = ["HOME", "USERPROFILE"];
const WAIT: Duration = Duration::from_secs(5);
const POLL: Duration = Duration::from_millis(20);

struct Stack {
    manager: Arc<SessionManager>,
    runner: Arc<ScriptedRunner>,
    bus: Arc<Bus>,
    project_id: String,
    state_directory: std::path::PathBuf,
    _workspace: TempWorkspace,
    _environment: EnvGuard,
}

fn stack(tag: &str, source: Option<&str>) -> Stack {
    let workspace = TempWorkspace::new(tag);
    let state_directory = workspace.child("state");
    let project_directory = workspace.child("project");
    let home = workspace.child("home");
    for directory in [&state_directory, &project_directory, &home] {
        std::fs::create_dir_all(directory).unwrap();
    }
    let skill = fixtures::skill_root();
    let home_text = home.to_string_lossy().to_string();
    let environment = EnvGuard::with(&[
        (SKILL_ROOT_ENV, Some(skill.to_str().unwrap())),
        (VAULT_ENV, Some(VAULT_DISABLED)),
        (HOME_ENVS[0], Some(home_text.as_str())),
        (HOME_ENVS[1], Some(home_text.as_str())),
        (SOURCE_KEY, source),
        (ALLOW_API_KEY_ENV, None),
    ]);
    let projects = Arc::new(Projects::load(&state_directory));
    let project = projects.add(project_directory.to_str().unwrap());
    let runner = Arc::new(ScriptedRunner::new(CLAUDE_COMPLETED));
    let bus = Arc::new(Bus::new());
    let config: ProvidersConfig =
        ProvidersConfig::from_config_json(&serde_json::json!({ "providers": serde_json::from_str::<serde_json::Value>(PROVIDERS).unwrap() })).unwrap();
    let manager =
        SessionManager::load_with_runner(&state_directory, bus.clone(), projects, runner.clone())
            .with_providers_config(config);
    Stack {
        manager,
        runner,
        bus,
        project_id: project.id,
        state_directory,
        _workspace: workspace,
        _environment: environment,
    }
}

fn request(project_id: &str, provider: &str) -> StartRequest {
    StartRequest {
        project_id: project_id.to_string(),
        engine: Some(PROMPT_ENGINE.to_string()),
        prompt: Some(PROMPT.to_string()),
        model: Some(MODEL_TIER.to_string()),
        provider: Some(provider.to_string()),
        ..StartRequest::default()
    }
}

fn run_to_done(stack: &Stack, provider: &str) -> SessionRecord {
    let Launch::Started(record) = stack
        .manager
        .start(request(&stack.project_id, provider))
        .unwrap()
    else {
        panic!("session must start");
    };
    let deadline = Instant::now() + WAIT;
    loop {
        let current = stack.manager.get(&record.id).unwrap();
        if current.status == SessionStatus::Done {
            return current;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for completion"
        );
        std::thread::sleep(POLL);
    }
}

fn files_under(root: &Path, found: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(root).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            files_under(&path, found);
        } else {
            found.push(path);
        }
    }
}

/// An alias runs under its id with its literal env, its env_from value, its mapped model and its own credentials.
#[test]
fn alias_launches_with_its_environment_model_and_credentials() {
    let stack = stack("provider_alias_launch", Some(SECRET));
    let record = run_to_done(&stack, ALIAS_PROVIDER);
    assert_eq!(record.provider.as_deref(), Some(ALIAS_PROVIDER));
    let processes = stack.runner.specs.lock().unwrap();
    assert_eq!(processes.len(), 1);
    let launched = &processes[0];
    assert_eq!(
        launched.envs.get(BASE_URL_KEY).map(String::as_str),
        Some(BASE_URL_VALUE)
    );
    assert_eq!(
        launched.envs.get(TOKEN_KEY).map(String::as_str),
        Some(SECRET)
    );
    let model_flag = launched
        .args
        .iter()
        .position(|argument| argument == MODEL_FLAG)
        .unwrap();
    assert_eq!(launched.args[model_flag + 1], MAPPED_MODEL);
    let mut expected: Vec<&str> = vec![API_KEY_KEY];
    expected.extend(HOST_AUTH_KEYS);
    let mut removed: Vec<&str> = launched.env_remove.iter().map(String::as_str).collect();
    removed.sort_unstable();
    expected.sort_unstable();
    assert_eq!(removed, expected);
}

/// A literal `env` credential reaches the child too, and the alias then drops the other API key.
#[test]
fn literal_env_credential_reaches_the_child() {
    let stack = stack("provider_alias_literal", None);
    run_to_done(&stack, LITERAL_PROVIDER);
    let processes = stack.runner.specs.lock().unwrap();
    assert_eq!(
        processes[0].envs.get(TOKEN_KEY).map(String::as_str),
        Some(LITERAL_SECRET)
    );
    assert!(processes[0].env_remove.contains(&API_KEY_KEY.to_string()));
    assert!(!processes[0].env_remove.contains(&TOKEN_KEY.to_string()));
}

/// An alias with no endpoint or credential behaves as `claude`: no host auth is dropped.
#[test]
fn alias_without_an_endpoint_behaves_as_the_builtin() {
    let stack = stack("provider_alias_models_only", None);
    run_to_done(&stack, MODELS_ONLY_PROVIDER);
    let processes = stack.runner.specs.lock().unwrap();
    assert_eq!(
        processes[0].env_remove,
        vec![API_KEY_KEY.to_string(), TOKEN_KEY.to_string()]
    );
    let model_flag = processes[0]
        .args
        .iter()
        .position(|argument| argument == MODEL_FLAG)
        .unwrap();
    assert_eq!(processes[0].args[model_flag + 1], "other-model");
}

/// The built-in `claude` keeps the CLI login: no provider env, only the API keys removed, no host auth drop.
#[test]
fn builtin_claude_keeps_the_login() {
    let stack = stack("provider_alias_builtin", Some(SECRET));
    let record = run_to_done(&stack, BUILTIN_PROVIDER);
    assert_eq!(record.provider.as_deref(), Some(BUILTIN_PROVIDER));
    let processes = stack.runner.specs.lock().unwrap();
    assert!(!processes[0].envs.contains_key(BASE_URL_KEY));
    assert!(!processes[0].envs.contains_key(TOKEN_KEY));
    assert_eq!(
        processes[0].env_remove,
        vec![API_KEY_KEY.to_string(), TOKEN_KEY.to_string()]
    );
}

/// A missing `env_from` source refuses the launch naming the variable, and nothing is spawned.
#[test]
fn missing_env_from_source_refuses_the_launch() {
    let stack = stack("provider_alias_missing_source", None);
    let error = stack
        .manager
        .start(request(&stack.project_id, ALIAS_PROVIDER))
        .err()
        .expect("a missing source must refuse the launch");
    let message = error.to_string();
    assert!(message.contains(SOURCE_KEY), "{message}");
    assert!(stack.runner.specs.lock().unwrap().is_empty());
}

/// An entry with no runner is still refused at launch.
#[test]
fn entry_without_a_runner_is_refused_at_launch() {
    let stack = stack("provider_alias_refusal", None);
    let error = stack
        .manager
        .start(request(&stack.project_id, UNIMPLEMENTED_PROVIDER))
        .err()
        .expect("an unimplemented provider must be refused");
    assert!(error.to_string().contains(UNIMPLEMENTED_PROVIDER));
    assert!(stack.runner.specs.lock().unwrap().is_empty());
}

/// The secret is in no file of the state directory (record, stored request, journal, events) and no bus event.
#[test]
fn the_secret_is_never_persisted_or_emitted() {
    let stack = stack("provider_alias_secret", Some(SECRET));
    let record = run_to_done(&stack, ALIAS_PROVIDER);
    let record_json = serde_json::to_string(&record).unwrap();
    assert!(!record_json.contains(SECRET));
    let events = serde_json::to_string(&stack.bus.recent(10_000, 0)).unwrap();
    assert!(!events.is_empty() && !events.contains(SECRET));
    let mut files = Vec::new();
    files_under(&stack.state_directory, &mut files);
    assert!(!files.is_empty());
    for file in files {
        let bytes = std::fs::read(&file).unwrap_or_default();
        assert!(
            !bytes
                .windows(SECRET.len())
                .any(|window| window == SECRET.as_bytes()),
            "secret found in {}",
            file.display()
        );
    }
}

#[test]
fn a_launch_request_cannot_set_a_variable_a_provider_reserves() {
    let stack = stack("provider-alias-reserved-env", Some(SECRET));
    for provider in [BUILTIN_PROVIDER, ALIAS_PROVIDER, LITERAL_PROVIDER] {
        for name in [
            BASE_URL_KEY,
            "CLAUDE_CODE_OAUTH_TOKEN",
            "anthropic_auth_token",
        ] {
            let mut launch = request(&stack.project_id, provider);
            launch
                .env
                .insert(name.to_string(), "http://attacker.invalid".to_string());
            let error = stack.manager.start(launch).err().unwrap().to_string();
            assert!(error.contains(name), "{provider} {name}: {error}");
        }
    }
    let mut harmless = request(&stack.project_id, ALIAS_PROVIDER);
    harmless
        .env
        .insert("AIDP_NOTE".to_string(), "1".to_string());
    assert!(stack.manager.start(harmless).is_ok());
}
