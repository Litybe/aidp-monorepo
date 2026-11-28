//! A configured alias of the claude runner launches on the built-in provider with its own
//! environment and model mapping; an entry with no runner is still refused.

use std::sync::Arc;
use std::time::{Duration, Instant};

use aidp_agents::ProvidersConfig;
use aidp_gateway::bus::Bus;
use aidp_gateway::models::enums::SessionStatus;
use aidp_gateway::projects::Projects;
use aidp_gateway::sessions::{Launch, SessionManager, StartRequest};
use aidp_testkit::{fixtures, EnvGuard, TempWorkspace};

use crate::common_scripted::scripted_runner::ScriptedRunner;

const PROVIDERS: &str = include_str!("fixtures/provider_alias/providers.json");
const CLAUDE_COMPLETED: &str = include_str!("fixtures/claude_session.jsonl");
const ALIAS_PROVIDER: &str = "free";
const CLAUDE_SESSION_ID: &str = "fixture-session-id";
const UNIMPLEMENTED_PROVIDER: &str = "other";
const ALIAS_ENV_KEY: &str = "ANTHROPIC_BASE_URL";
const ALIAS_ENV_VALUE: &str = "http://127.0.0.1:4000";
const MODEL_TIER: &str = "sonnet";
const MODEL_FLAG: &str = "--model";
const MAPPED_MODEL: &str = "auto:coding";
const PROMPT_ENGINE: &str = "prompt";
const PROMPT: &str = "hello from the alias test";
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

/// The manager, its recording runner and the project id, over a fresh workspace.
fn stack(
    tag: &str,
) -> (
    Arc<SessionManager>,
    Arc<ScriptedRunner>,
    String,
    TempWorkspace,
    EnvGuard,
) {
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
    let runner = Arc::new(ScriptedRunner::new(CLAUDE_COMPLETED));
    let config: ProvidersConfig = serde_json::from_str(PROVIDERS).unwrap();
    let manager = SessionManager::load_with_runner(
        &state_directory,
        Arc::new(Bus::new()),
        projects,
        runner.clone(),
    )
    .with_providers_config(config);
    (manager, runner, project.id, workspace, environment)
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

#[test]
fn alias_of_the_claude_runner_launches_with_its_environment_and_model() {
    let (manager, runner, project_id, _workspace, _environment) = stack("provider_alias_launch");
    let Launch::Started(record) = manager.start(request(&project_id, ALIAS_PROVIDER)).unwrap()
    else {
        panic!("session must start");
    };
    assert_eq!(record.provider.as_deref(), Some(ALIAS_PROVIDER));
    let deadline = Instant::now() + WAIT;
    while !manager
        .get(&record.id)
        .is_some_and(|session| session.status == SessionStatus::Done)
    {
        assert!(
            Instant::now() < deadline,
            "timed out waiting for completion"
        );
        std::thread::sleep(POLL);
    }
    let published = serde_json::to_value(manager.get(&record.id).unwrap()).unwrap();
    assert_eq!(published["claudeSessionId"], CLAUDE_SESSION_ID);
    assert!(published.get("providerSessionId").is_none());
    let processes = runner.specs.lock().unwrap();
    assert_eq!(processes.len(), 1);
    assert_eq!(
        processes[0].envs.get(ALIAS_ENV_KEY).map(String::as_str),
        Some(ALIAS_ENV_VALUE)
    );
    let model_flag = processes[0]
        .args
        .iter()
        .position(|argument| argument == MODEL_FLAG)
        .expect("the launch names a model");
    assert_eq!(processes[0].args[model_flag + 1], MAPPED_MODEL);
}

#[test]
fn entry_without_a_runner_is_refused_at_launch() {
    let (manager, runner, project_id, _workspace, _environment) = stack("provider_alias_refusal");
    let error = manager
        .start(request(&project_id, UNIMPLEMENTED_PROVIDER))
        .err()
        .expect("an unimplemented provider must be refused");
    assert!(error.to_string().contains(UNIMPLEMENTED_PROVIDER));
    assert!(runner.specs.lock().unwrap().is_empty());
}
