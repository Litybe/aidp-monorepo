//! An `auto` session takes the provider of the matching rule, skips a provider under cooldown or
//! on an exhausted subscription window, starts a cooldown when it ends on a quota error, and logs
//! every decision with its outcome.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use aidp_agents::ProvidersConfig;
use aidp_gateway::bus::Bus;
use aidp_gateway::models::enums::SessionStatus;
use aidp_gateway::projects::Projects;
use aidp_gateway::routing::{cooldowns_file, decisions_file, load_cooldowns};
use aidp_gateway::sessions::{
    Launch, RateLimitInfo, RateLimitWindow, SessionManager, SessionRecord, StartRequest,
};
use aidp_testkit::{fixtures, EnvGuard, TempWorkspace};
use serde_json::Value;

use crate::common_scripted::scripted_runner::ScriptedRunner;

const CONFIG: &str = include_str!("fixtures/routing/config.json");
const GEMINI_COMPLETED: &str = include_str!("fixtures/gemini/success.jsonl");
const GEMINI_QUOTA: &str = include_str!("fixtures/gemini/result_error.jsonl");
const AUTO: &str = "auto";
const GEMINI: &str = "gemini";
const CLAUDE: &str = "claude";
const FREE: &str = "free";
const MODEL_TIER: &str = "sonnet";
const PROMPT_ENGINE: &str = "prompt";
const PROMPT: &str = "route me";
const STATE_DIRECTORY: &str = "state";
const PROJECT_DIRECTORY: &str = "project";
const HOME_DIRECTORY: &str = "home";
const SKILL_ROOT_ENV: &str = "AIDP_SKILL_ROOT";
const VAULT_ENV: &str = "AIDP_VAULT";
const HOME_ENV: &str = "HOME";
const USERPROFILE_ENV: &str = "USERPROFILE";
const VAULT_DISABLED: &str = "off";
const HOUR_MS: i64 = 3_600_000;
const WINDOW_UTILIZATION: f64 = 0.97;
const WAIT: Duration = Duration::from_secs(5);
const POLL: Duration = Duration::from_millis(20);

struct Stack {
    manager: Arc<SessionManager>,
    runner: Arc<ScriptedRunner>,
    project_id: String,
    state_directory: PathBuf,
    projects: Arc<Projects>,
    _workspace: TempWorkspace,
    _environment: EnvGuard,
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64
}

fn config() -> ProvidersConfig {
    let json: Value = serde_json::from_str(CONFIG).unwrap();
    ProvidersConfig::from_config_json(&json).unwrap()
}

fn load_manager(
    state_directory: &Path,
    projects: &Arc<Projects>,
    runner: &Arc<ScriptedRunner>,
) -> Arc<SessionManager> {
    SessionManager::load_with_runner(
        state_directory,
        Arc::new(Bus::new()),
        projects.clone(),
        runner.clone(),
    )
    .with_providers_config(config())
}

fn stack(tag: &str, stdout: &str, before_load: impl FnOnce(&Path)) -> Stack {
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
    before_load(&state_directory);
    let projects = Arc::new(Projects::load(&state_directory));
    let project = projects.add(project_directory.to_str().unwrap());
    let runner = Arc::new(ScriptedRunner::new(stdout));
    Stack {
        manager: load_manager(&state_directory, &projects, &runner),
        runner,
        project_id: project.id,
        state_directory,
        projects,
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

fn run_to_end(manager: &Arc<SessionManager>, project_id: &str, provider: &str) -> SessionRecord {
    let Launch::Started(record) = manager.start(request(project_id, provider)).unwrap() else {
        panic!("session must start");
    };
    let deadline = Instant::now() + WAIT;
    loop {
        let session = manager.get(&record.id).expect("session is stored");
        if session.status != SessionStatus::Running && session.ended_at.is_some() {
            return session;
        }
        assert!(Instant::now() < deadline, "timed out waiting for the end");
        std::thread::sleep(POLL);
    }
}

fn wait_for_lines(state_directory: &Path, count: usize) -> Vec<Value> {
    let deadline = Instant::now() + WAIT;
    loop {
        let text = std::fs::read_to_string(decisions_file(state_directory)).unwrap_or_default();
        let lines: Vec<Value> = text
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        if lines.len() >= count {
            return lines;
        }
        assert!(Instant::now() < deadline, "decision log has {lines:?}");
        std::thread::sleep(POLL);
    }
}

fn programs(runner: &ScriptedRunner) -> Vec<String> {
    runner
        .specs
        .lock()
        .unwrap()
        .iter()
        .map(|spec| spec.program.clone())
        .collect()
}

#[test]
fn an_auto_session_takes_the_provider_of_the_matching_rule_and_logs_it() {
    let stack = stack("routing_rule", GEMINI_COMPLETED, |_| {});
    let session = run_to_end(&stack.manager, &stack.project_id, AUTO);
    assert_eq!(session.status, SessionStatus::Done);
    assert_eq!(session.provider.as_deref(), Some(GEMINI));
    assert_eq!(programs(&stack.runner), [GEMINI]);

    let lines = wait_for_lines(&stack.state_directory, 2);
    assert_eq!(lines[0]["event"], "decision");
    assert_eq!(lines[0]["decisionId"], session.id.as_str());
    assert_eq!(lines[0]["sessionId"], session.id.as_str());
    assert_eq!(lines[0]["rule"], "sessions");
    assert_eq!(lines[0]["kind"], "session");
    assert_eq!(lines[0]["role"], "executor");
    assert_eq!(lines[0]["tier"], MODEL_TIER);
    assert_eq!(lines[0]["promptChars"], PROMPT.len());
    assert_eq!(lines[0]["chain"], serde_json::json!([GEMINI, CLAUDE, FREE]));
    assert_eq!(lines[0]["chosen"], GEMINI);
    assert_eq!(lines[0]["noneAvailable"], false);
    assert_eq!(lines[1]["event"], "outcome");
    assert_eq!(lines[1]["decisionId"], session.id.as_str());
    assert_eq!(lines[1]["outcome"], "done");
    assert_eq!(lines[1]["quotaError"], false);
}

#[test]
fn an_explicit_provider_is_never_routed_or_logged() {
    let stack = stack("routing_explicit", GEMINI_COMPLETED, |_| {});
    let session = run_to_end(&stack.manager, &stack.project_id, GEMINI);
    assert_eq!(session.provider.as_deref(), Some(GEMINI));
    assert!(!decisions_file(&stack.state_directory).exists());
}

#[test]
fn a_provider_under_cooldown_is_skipped_and_the_skip_is_logged() {
    let stack = stack("routing_cooldown", GEMINI_COMPLETED, |state_directory| {
        let stored = format!(r#"{{"untilMs":{{"{GEMINI}":{}}}}}"#, now_ms() + HOUR_MS);
        std::fs::write(cooldowns_file(state_directory), stored).unwrap();
    });
    let session = run_to_end(&stack.manager, &stack.project_id, AUTO);
    assert_eq!(session.provider.as_deref(), Some(CLAUDE));
    assert_eq!(programs(&stack.runner), [CLAUDE]);
    let lines = wait_for_lines(&stack.state_directory, 1);
    assert_eq!(lines[0]["chosen"], CLAUDE);
    assert_eq!(lines[0]["skipped"][0]["provider"], GEMINI);
    assert!(lines[0]["skipped"][0]["reason"]
        .as_str()
        .unwrap()
        .starts_with("cooldown until"));
}

#[test]
fn an_exhausted_subscription_window_skips_claude_but_not_an_alias() {
    let stack = stack("routing_window", GEMINI_COMPLETED, |state_directory| {
        let info = RateLimitInfo {
            status: "allowed".to_string(),
            is_using_overage: false,
            five_hour: Some(RateLimitWindow {
                utilization: WINDOW_UTILIZATION,
                resets_at: now_ms() / 1000 + 3600,
            }),
            seven_day: None,
            observed_at: now_ms(),
        };
        aidp_gateway::usage::append_rate_limit(state_directory, &info);
    });
    let mut asked = request(&stack.project_id, AUTO);
    asked.template_id = None;
    asked.route_role = Some("planner".to_string());
    asked.route_stage = Some("plan".to_string());
    let Launch::Started(record) = stack.manager.start(asked).unwrap() else {
        panic!("session must start");
    };
    assert_eq!(record.provider.as_deref(), Some(FREE));
    let lines = wait_for_lines(&stack.state_directory, 1);
    assert_eq!(lines[0]["rule"], "default");
    assert_eq!(lines[0]["kind"], "stage");
    assert_eq!(lines[0]["stage"], "plan");
    assert_eq!(lines[0]["chain"], serde_json::json!([CLAUDE, FREE]));
    assert_eq!(lines[0]["chosen"], FREE);
    assert_eq!(lines[0]["skipped"][0]["provider"], CLAUDE);
    assert_eq!(
        lines[0]["skipped"][0]["reason"],
        "subscription window five_hour at 97%"
    );
}

#[test]
fn a_quota_error_starts_a_cooldown_that_survives_a_restart() {
    let stack = stack("routing_quota", GEMINI_QUOTA, |_| {});
    let first = run_to_end(&stack.manager, &stack.project_id, AUTO);
    assert_eq!(first.status, SessionStatus::Failed);
    assert_eq!(first.provider.as_deref(), Some(GEMINI));
    let cooldowns = load_cooldowns(&stack.state_directory, now_ms());
    assert!(cooldowns[GEMINI] > now_ms());
    assert!(stack.manager.take_quota_failure(&first.id));
    assert!(!stack.manager.take_quota_failure(&first.id));

    let lines = wait_for_lines(&stack.state_directory, 2);
    assert_eq!(lines[1]["event"], "outcome");
    assert_eq!(lines[1]["outcome"], "failed");
    assert_eq!(lines[1]["quotaError"], true);
    assert_eq!(lines[1]["provider"], GEMINI);

    let second = run_to_end(&stack.manager, &stack.project_id, AUTO);
    assert_eq!(second.provider.as_deref(), Some(CLAUDE));

    let restarted = load_manager(&stack.state_directory, &stack.projects, &stack.runner);
    let third = run_to_end(&restarted, &stack.project_id, AUTO);
    assert_eq!(third.provider.as_deref(), Some(CLAUDE));
    assert_eq!(programs(&stack.runner), [GEMINI, CLAUDE, CLAUDE]);
}

#[test]
fn a_failure_that_is_not_a_quota_error_starts_no_cooldown() {
    let runner_stdout = GEMINI_QUOTA.replace("Quota exceeded for this model", "compile failed");
    let stack = stack("routing_other_failure", &runner_stdout, |_| {});
    let session = run_to_end(&stack.manager, &stack.project_id, AUTO);
    assert_eq!(session.status, SessionStatus::Failed);
    assert!(load_cooldowns(&stack.state_directory, now_ms()).is_empty());
    let lines = wait_for_lines(&stack.state_directory, 2);
    assert_eq!(lines[1]["quotaError"], false);
}
