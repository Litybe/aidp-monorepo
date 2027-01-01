//! An `auto` session takes the provider of the matching rule, skips a provider under cooldown or
//! on an exhausted subscription window, starts a cooldown when it ends on a quota error, and logs
//! every decision with its outcome.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use aidp_agents::models::rate_limit_window::RateLimitWindow;
use aidp_agents::ProvidersConfig;
use aidp_gateway_base::bus::Bus;
use aidp_gateway_base::models::enums::session_status::SessionStatus;
use aidp_gateway_base::models::{
    launch::Launch, rate_limit_info::RateLimitInfo, session_record::SessionRecord,
    start_request::StartRequest,
};
use aidp_gateway_sessions::projects::Projects;
use aidp_gateway_sessions::routing::{cooldowns_file, decisions_file, load_cooldowns};
use aidp_gateway_sessions::sessions::SessionManager;
use aidp_testkit::scripted_runner::ScriptedRunner;
use aidp_testkit::wait::{holds_within, wait_for};
use aidp_testkit::{env_guard::EnvGuard, fixtures, temp_workspace::TempWorkspace};
use serde_json::Value;

const CONFIG: &str = include_str!("fixtures/routing/config.json");
const GEMINI_COMPLETED: &str =
    include_str!("../../aidp-provider-gemini/tests/fixtures/gemini/success.jsonl");
const GEMINI_QUOTA: &str =
    include_str!("../../aidp-provider-gemini/tests/fixtures/gemini/result_error.jsonl");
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
const GEMINI_BIN_ENV: &str = "AIDP_GEMINI_BIN";
const GEMINI_BINARY: &str = "gemini-stub";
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
    stack_with(tag, ScriptedRunner::spawn_only(stdout), before_load)
}

fn stack_with(tag: &str, runner: ScriptedRunner, before_load: impl FnOnce(&Path)) -> Stack {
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
    before_load(&state_directory);
    let projects = Arc::new(Projects::load(&state_directory));
    let project = projects.add(project_directory.to_str().unwrap());
    let runner = Arc::new(runner);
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
    wait_for("the end", WAIT, || {
        let session = manager.get(&record.id).expect("session is stored");
        (session.status != SessionStatus::Running && session.ended_at.is_some()).then_some(session)
    })
}

fn wait_for_lines(state_directory: &Path, count: usize) -> Vec<Value> {
    let mut lines: Vec<Value> = Vec::new();
    let complete = holds_within(WAIT, || {
        let text = std::fs::read_to_string(decisions_file(state_directory)).unwrap_or_default();
        lines = text
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        lines.len() >= count
    });
    assert!(complete, "decision log has {lines:?}");
    lines
}

fn programs(runner: &ScriptedRunner) -> Vec<String> {
    runner
        .specs()
        .iter()
        .map(|spec| {
            let name = Path::new(&spec.program).file_name().unwrap();
            match name.to_str().unwrap() {
                GEMINI_BINARY => GEMINI.to_string(),
                other => other.to_string(),
            }
        })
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
        aidp_gateway_sessions::usage::append_rate_limit(state_directory, &info);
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

fn log_lines(state_directory: &Path) -> Vec<Value> {
    std::fs::read_to_string(decisions_file(state_directory))
        .unwrap_or_default()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

fn write_cooldowns(state_directory: &Path, providers: &[&str], until_ms: i64) {
    let entries: Vec<String> = providers
        .iter()
        .map(|provider| format!(r#""{provider}":{until_ms}"#))
        .collect();
    let stored = format!(r#"{{"untilMs":{{{}}}}}"#, entries.join(","));
    std::fs::write(cooldowns_file(state_directory), stored).unwrap();
}

/// New: a cooldown whose end is past is ignored, so the first provider of the chain is chosen again.
#[test]
fn an_expired_cooldown_no_longer_skips_its_provider() {
    let stack = stack("routing_expiry", GEMINI_COMPLETED, |state_directory| {
        write_cooldowns(state_directory, &[GEMINI], now_ms() - HOUR_MS);
    });
    let session = run_to_end(&stack.manager, &stack.project_id, AUTO);
    assert_eq!(session.provider.as_deref(), Some(GEMINI));
    assert_eq!(
        wait_for_lines(&stack.state_directory, 1)[0]["skipped"],
        serde_json::json!([])
    );
}

/// New: with every provider of the chain cooling down the first one is still chosen, flagged
/// `noneAvailable`, as in PR 70; the launch is not refused.
#[test]
fn with_no_provider_available_the_first_of_the_chain_launches_and_is_flagged() {
    let stack = stack("routing_none", GEMINI_COMPLETED, |state_directory| {
        write_cooldowns(state_directory, &[GEMINI, CLAUDE, FREE], now_ms() + HOUR_MS);
    });
    let session = run_to_end(&stack.manager, &stack.project_id, AUTO);
    assert_eq!(session.provider.as_deref(), Some(GEMINI));
    let lines = wait_for_lines(&stack.state_directory, 1);
    assert_eq!(lines[0]["noneAvailable"], true);
    assert_eq!(lines[0]["skipped"].as_array().unwrap().len(), 3);
}

/// New: a decision line and an outcome line, once each, and no cooldown file for a clean session.
#[test]
fn a_clean_session_logs_one_decision_and_one_outcome_and_writes_no_cooldown() {
    let stack = stack("routing_once", GEMINI_COMPLETED, |_| {});
    run_to_end(&stack.manager, &stack.project_id, AUTO);
    wait_for_lines(&stack.state_directory, 2);
    std::thread::sleep(POLL * 5);
    let lines = log_lines(&stack.state_directory);
    let events: Vec<&str> = lines
        .iter()
        .map(|line| line["event"].as_str().unwrap())
        .collect();
    assert_eq!(events, ["decision", "outcome"]);
    assert!(!cooldowns_file(&stack.state_directory).exists());
}

/// New: a second quota failure of a provider that is already cooling down rewrites nothing.
#[test]
fn a_repeated_quota_failure_during_a_cooldown_does_not_rewrite_the_file() {
    let stack = stack("routing_unchanged", GEMINI_QUOTA, |_| {});
    run_to_end(&stack.manager, &stack.project_id, GEMINI);
    let file = cooldowns_file(&stack.state_directory);
    let first = std::fs::read_to_string(&file).unwrap();
    let modified = std::fs::metadata(&file).unwrap().modified().unwrap();
    std::thread::sleep(Duration::from_millis(50));
    let second = run_to_end(&stack.manager, &stack.project_id, GEMINI);
    assert_eq!(second.status, SessionStatus::Failed);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), first);
    assert_eq!(
        std::fs::metadata(&file).unwrap().modified().unwrap(),
        modified
    );
}

/// New: clearing a cooldown puts the provider back in the chains and rewrites the file once;
/// clearing a provider that is not cooling down changes nothing.
#[test]
fn clearing_a_cooldown_restores_the_provider() {
    let stack = stack("routing_clear", GEMINI_COMPLETED, |state_directory| {
        write_cooldowns(state_directory, &[GEMINI], now_ms() + HOUR_MS);
    });
    assert!(!stack.manager.clear_cooldown(CLAUDE));
    assert!(stack.manager.clear_cooldown(GEMINI));
    assert!(!stack.manager.clear_cooldown(GEMINI));
    assert!(load_cooldowns(&stack.state_directory, now_ms()).is_empty());
    let session = run_to_end(&stack.manager, &stack.project_id, AUTO);
    assert_eq!(session.provider.as_deref(), Some(GEMINI));
}

/// New: the status lists every registered provider with its cooldown, and the preview decides
/// without logging anything.
#[test]
fn the_status_and_the_preview_leave_no_trace() {
    let stack = stack("routing_status", GEMINI_COMPLETED, |state_directory| {
        write_cooldowns(state_directory, &[GEMINI], now_ms() + HOUR_MS);
    });
    let status = stack.manager.routing_status();
    let gemini = status.iter().find(|row| row.provider == GEMINI).unwrap();
    assert!(gemini.cooldown_until_ms.is_some());
    assert!(gemini
        .unavailable
        .as_deref()
        .unwrap()
        .starts_with("cooldown until"));
    let claude = status.iter().find(|row| row.provider == CLAUDE).unwrap();
    assert!(claude.on_subscription && claude.unavailable.is_none());
    let free = status.iter().find(|row| row.provider == FREE).unwrap();
    assert!(!free.on_subscription);
    let request = aidp_agents::RouteRequest {
        role: "executor".to_string(),
        ..aidp_agents::RouteRequest::default()
    };
    assert_eq!(stack.manager.preview_route(&request).chosen, CLAUDE);
    assert!(!decisions_file(&stack.state_directory).exists());
}

/// New: a session resumed from an auto-routed one stays on its provider and is not routed again.
#[test]
fn a_resumed_session_keeps_the_provider_and_logs_no_new_decision() {
    let stack = stack("routing_resume", GEMINI_COMPLETED, |_| {});
    let first = run_to_end(&stack.manager, &stack.project_id, AUTO);
    wait_for_lines(&stack.state_directory, 2);
    let mut again = request(&stack.project_id, AUTO);
    again.resume_from = Some(first.id.clone());
    let Launch::Started(resumed) = stack.manager.start(again).unwrap() else {
        panic!("session must start");
    };
    assert_eq!(resumed.provider.as_deref(), Some(GEMINI));
    std::thread::sleep(POLL * 5);
    assert_eq!(log_lines(&stack.state_directory).len(), 2);
}

const CLAUDE_ASSISTANT_ABOUT_LIMITS: &str = r#"{"type":"system","subtype":"init","session_id":"s","model":"claude-sonnet-5","tools":[]}
{"type":"assistant","message":{"role":"assistant","content":[{"type":"text","text":"Adding rate limit and quota exceeded handling, rate_limit_error, usage limit reached"}]}}
"#;
const CLAUDE_UNRELATED_FAILURE: &str = r#"{"type":"result","subtype":"error_max_turns","is_error":true,"result":"","duration_ms":1}
"#;
const CLAUDE_PROVIDER_QUOTA: &str = r#"{"type":"result","subtype":"success","is_error":true,"result":"API Error: 429 {\"type\":\"error\",\"error\":{\"type\":\"rate_limit_error\"}}","duration_ms":1}
"#;

fn claude_chosen(tag: &str, runner: ScriptedRunner) -> Stack {
    stack_with(tag, runner, |state_directory| {
        write_cooldowns(state_directory, &[GEMINI], now_ms() + HOUR_MS);
    })
}

#[test]
fn assistant_text_about_rate_limits_with_an_unrelated_failure_starts_no_cooldown() {
    let stdout = format!("{CLAUDE_ASSISTANT_ABOUT_LIMITS}{CLAUDE_UNRELATED_FAILURE}");
    let stack = claude_chosen(
        "routing_assistant_text",
        ScriptedRunner::spawn_only(&stdout),
    );
    let session = run_to_end(&stack.manager, &stack.project_id, AUTO);
    assert_eq!(session.provider.as_deref(), Some(CLAUDE));
    assert_eq!(session.status, SessionStatus::Failed);
    assert!(!load_cooldowns(&stack.state_directory, now_ms()).contains_key(CLAUDE));
    assert_eq!(
        wait_for_lines(&stack.state_directory, 2)[1]["quotaError"],
        false
    );
    assert!(!stack.manager.take_quota_failure(&session.id));
}

#[test]
fn a_failed_turn_with_a_precise_provider_error_starts_a_cooldown() {
    let stdout = format!("{CLAUDE_ASSISTANT_ABOUT_LIMITS}{CLAUDE_PROVIDER_QUOTA}");
    let stack = claude_chosen(
        "routing_provider_error",
        ScriptedRunner::spawn_only(&stdout),
    );
    let session = run_to_end(&stack.manager, &stack.project_id, AUTO);
    assert_eq!(session.provider.as_deref(), Some(CLAUDE));
    assert!(load_cooldowns(&stack.state_directory, now_ms()).contains_key(CLAUDE));
    assert_eq!(
        wait_for_lines(&stack.state_directory, 2)[1]["quotaError"],
        true
    );
}

#[test]
fn a_non_zero_exit_without_a_failed_turn_starts_no_cooldown() {
    let stack = claude_chosen(
        "routing_exit_only",
        ScriptedRunner::spawn_only(CLAUDE_ASSISTANT_ABOUT_LIMITS).exiting(1),
    );
    let session = run_to_end(&stack.manager, &stack.project_id, AUTO);
    assert_eq!(session.provider.as_deref(), Some(CLAUDE));
    assert_eq!(session.status, SessionStatus::Failed);
    assert!(!load_cooldowns(&stack.state_directory, now_ms()).contains_key(CLAUDE));
}

#[test]
fn a_providers_config_the_daemon_cannot_read_refuses_auto_and_alias_launches_loudly() {
    let workspace = TempWorkspace::new("routing_unreadable_config");
    let state_directory = workspace.child(STATE_DIRECTORY);
    let project_directory = workspace.child(PROJECT_DIRECTORY);
    let home = workspace.child(HOME_DIRECTORY);
    std::fs::create_dir_all(home.join(".aidp")).unwrap();
    std::fs::create_dir_all(&state_directory).unwrap();
    std::fs::create_dir_all(&project_directory).unwrap();
    std::fs::write(
        home.join(".aidp").join("config.json"),
        r#"{ "providers": { "default": "auto" }, "routing": { "default": ["claude"], "unknown_key": 1 } }"#,
    )
    .unwrap();
    let skill = fixtures::skill_root();
    let _environment = EnvGuard::with(&[
        (SKILL_ROOT_ENV, Some(skill.to_str().unwrap())),
        (VAULT_ENV, Some(VAULT_DISABLED)),
        (HOME_ENV, Some(home.to_str().unwrap())),
        (USERPROFILE_ENV, Some(home.to_str().unwrap())),
    ]);
    let projects = Arc::new(Projects::load(&state_directory));
    let project = projects.add(project_directory.to_str().unwrap());
    let manager = SessionManager::try_load_with_user_config(
        &state_directory,
        Arc::new(Bus::new()),
        projects,
        Arc::new(aidp_testkit::fake_git::FakeGit::new()),
    )
    .unwrap();
    assert!(manager.providers_error().unwrap().contains("unknown_key"));
    for provider in [Some(AUTO), Some(FREE), None] {
        let mut launch = request(&project.id, AUTO);
        launch.provider = provider.map(str::to_string);
        let error = manager.start(launch).err().unwrap().to_string();
        assert!(error.contains("cannot be read"), "{provider:?}: {error}");
        assert!(error.contains("unknown_key"), "{error}");
    }
    manager.set_providers_config(ProvidersConfig::default());
    assert!(manager.providers_error().is_none());
}

fn skipped_reason_of(line: &Value, provider: &str) -> String {
    line["skipped"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["provider"] == provider)
        .and_then(|entry| entry["reason"].as_str())
        .unwrap_or_default()
        .to_string()
}

/// New: a first-choice provider that refuses the launch (Gemini has no guarded `auto` mode) is
/// skipped with its reason in the decision log, and the next provider of the chain runs it.
#[test]
fn a_provider_that_refuses_the_spec_is_skipped_for_the_next_one() {
    let stack = stack("routing_refuses_auto_mode", GEMINI_COMPLETED, |_| {});
    let session = {
        let mut asked = request(&stack.project_id, AUTO);
        asked.permission_mode = Some("auto".to_string());
        let Launch::Started(record) = stack.manager.start(asked).unwrap() else {
            panic!("session must start");
        };
        record
    };
    assert_eq!(session.provider.as_deref(), Some(CLAUDE));
    let lines = wait_for_lines(&stack.state_directory, 1);
    assert_eq!(lines[0]["chosen"], CLAUDE);
    let reason = skipped_reason_of(&lines[0], GEMINI);
    assert!(
        reason.starts_with("refuses this launch") && reason.contains("bypass"),
        "{reason}"
    );
}

/// New: the autonomous profile is refused by Gemini without the opt-in; an auto-routed autonomous
/// stage moves on to the next provider instead of failing.
#[test]
fn an_autonomous_auto_routed_launch_skips_the_provider_without_the_opt_in() {
    let stack = stack("routing_refuses_autonomous", GEMINI_COMPLETED, |_| {});
    let mut asked = request(&stack.project_id, AUTO);
    asked.env = [("AIDP_AUTONOMOUS".to_string(), "1".to_string())].into();
    let Launch::Started(record) = stack.manager.start(asked).unwrap() else {
        panic!("session must start");
    };
    assert_eq!(record.provider.as_deref(), Some(CLAUDE));
    let lines = wait_for_lines(&stack.state_directory, 1);
    assert!(skipped_reason_of(&lines[0], GEMINI).contains("autonomous deny list"));
}
