use super::*;
use aidp_core::clock::SystemClock;
use aidp_flows::FAILURE_REASON_OUTPUT;
use aidp_gateway_base::models::budget_guard::AlwaysAllow;
use aidp_gateway_base::models::enums::agent_executor::AgentExecutor;
use std::sync::atomic::{AtomicBool, Ordering};

const ANY_KEY: &str = "KEY-1";
const REJECTED_RATE_STATUS: &str = "rejected";
const VAULT_DIRECTORY: &str = "vault";

/// A registry built with a PR status cache asks its locator, which the null source never does.
#[test]
fn registry_with_pr_status_reads_through_the_locator() {
    let consulted = Arc::new(AtomicBool::new(false));
    let flag = consulted.clone();
    let locate: TicketLocator = Arc::new(move |_key| {
        flag.store(true, Ordering::SeqCst);
        None
    });
    let cache = Arc::new(PrStatusCache::new(Box::new(SystemClock)));
    let registry = Registry::with_pr_status(cache, locate);
    assert!(registry.pr_status_source().status(ANY_KEY).is_none());
    assert!(consulted.load(Ordering::SeqCst));
}

/// A plain builtin registry never consults any locator.
#[test]
fn builtin_registry_hands_probes_the_null_source() {
    assert!(Registry::with_builtins()
        .pr_status_source()
        .status(ANY_KEY)
        .is_none());
}

#[test]
fn claude_is_blocked_by_the_subscription_window() {
    let directory = tempfile::tempdir().unwrap();
    let state = directory.path();
    let now = aidp_gateway_base::time::now_ms();
    aidp_gateway_sessions::usage::append_rate_limit(
        state,
        &aidp_gateway_base::models::rate_limit_info::RateLimitInfo {
            status: REJECTED_RATE_STATUS.to_string(),
            is_using_overage: false,
            five_hour: Some(aidp_agents::models::rate_limit_window::RateLimitWindow {
                utilization: 1.0,
                resets_at: now / 1000 + 3600,
            }),
            seven_day: None,
            observed_at: now,
        },
    );
    let sessions = SessionManager::load_with_runner(
        state,
        Arc::new(aidp_gateway_base::bus::Bus::new()),
        Arc::new(aidp_gateway_sessions::projects::Projects::load(state)),
        Arc::new(aidp_core::process_runner::ScriptedProcessRunner::new()),
    );
    let guard = RateLimitGuard::new(sessions, state.join(VAULT_DIRECTORY), Arc::new(SystemClock));
    assert!(!guard.allows(LAUNCH_TEMPLATE));
}

#[test]
fn rate_limit_guard_allows_when_fallback_provider_has_headroom() {
    let directory = tempfile::tempdir().unwrap();
    let state = directory.path();
    let now = aidp_gateway_base::time::now_ms();
    let config = aidp_agents::ProvidersConfig::from_config_json(&json!({
        "providers": {
            "default": "auto",
            "hermes-claude": { "runner": "hermes", "args": ["--provider", "anthropic"] },
            "hermes-agy": { "runner": "hermes", "args": ["--provider", "antigravity"] }
        },
        "routing": { "default": ["hermes-claude", "hermes-agy"] }
    }))
    .expect("multi-provider config");
    let sessions = SessionManager::load_with_runner(
        state,
        Arc::new(aidp_gateway_base::bus::Bus::new()),
        Arc::new(aidp_gateway_sessions::projects::Projects::load(state)),
        Arc::new(aidp_core::process_runner::ScriptedProcessRunner::new()),
    )
    .with_providers_config(config);
    sessions.note_provider_rate_limit(
        "hermes-claude",
        &aidp_gateway_base::models::rate_limit_info::RateLimitInfo {
            status: REJECTED_RATE_STATUS.to_string(),
            is_using_overage: false,
            five_hour: Some(aidp_agents::models::rate_limit_window::RateLimitWindow {
                utilization: 0.98,
                resets_at: now / 1000 + 3600,
            }),
            seven_day: None,
            observed_at: now,
        },
    );
    sessions.note_provider_rate_limit(
        "hermes-agy",
        &aidp_gateway_base::models::rate_limit_info::RateLimitInfo {
            status: "ok".to_string(),
            is_using_overage: false,
            five_hour: Some(aidp_agents::models::rate_limit_window::RateLimitWindow {
                utilization: 0.40,
                resets_at: now / 1000 + 3600,
            }),
            seven_day: None,
            observed_at: now,
        },
    );
    let guard = RateLimitGuard::new(
        sessions.clone(),
        state.join(VAULT_DIRECTORY),
        Arc::new(SystemClock),
    );
    assert!(guard.allows(LAUNCH_TEMPLATE));

    sessions.note_provider_rate_limit(
        "hermes-agy",
        &aidp_gateway_base::models::rate_limit_info::RateLimitInfo {
            status: REJECTED_RATE_STATUS.to_string(),
            is_using_overage: false,
            five_hour: Some(aidp_agents::models::rate_limit_window::RateLimitWindow {
                utilization: 0.96,
                resets_at: now / 1000 + 3600,
            }),
            seven_day: None,
            observed_at: now,
        },
    );
    assert!(!guard.allows(LAUNCH_TEMPLATE));
}

const LAUNCH_KEY: &str = "LOC-7";
const LAUNCH_STEP: &str = "dev";
const LAUNCH_TEMPLATE: &str = "dev";
const LAUNCH_INPUTS: &str = "inputs.json";
const LAUNCH_PROJECT_ID: &str = "project-1";
const LAUNCH_REPO: &str = "repo";

fn pipeline_launch(autonomous: bool) -> PipelineLaunch {
    PipelineLaunch {
        key: LAUNCH_KEY.to_string(),
        ticket_key: LAUNCH_KEY.to_string(),
        provider: None,
        permission_mode: None,
        limits: aidp_gateway_base::models::mcp_launch_limits::McpLaunchLimits::default(),
        step: LAUNCH_STEP.to_string(),
        template: LAUNCH_TEMPLATE.to_string(),
        project: aidp_gateway_base::models::project_ref::ProjectRef {
            id: LAUNCH_PROJECT_ID.to_string(),
            path: PathBuf::from(LAUNCH_REPO),
            repo: LAUNCH_REPO.to_string(),
        },
        inputs_file: PathBuf::from(LAUNCH_INPUTS),
        auto_approve_gates: None,
        autonomous,
        headless: false,
        engine: None,
        effort: None,
        agent_executor: AgentExecutor::Internal,
        project_checkout: false,
        flow: Default::default(),
        flow_mcp: Vec::new(),
    }
}

/// The launch of an external-agents flow carries the mode to the session request.
#[test]
fn pipeline_start_request_carries_the_agent_executor() {
    let mut launch = pipeline_launch(false);
    assert_eq!(
        pipeline_start_request(&launch).agent_executor,
        AgentExecutor::Internal
    );
    launch.agent_executor = AgentExecutor::External;
    assert_eq!(
        pipeline_start_request(&launch).agent_executor,
        AgentExecutor::External
    );
}

/// An autonomous ticket step launches its session with the autonomous switch.
#[test]
fn pipeline_start_request_exports_autonomous_switch() {
    assert_eq!(
        pipeline_start_request(&pipeline_launch(true)).env,
        autonomous_env()
    );
}

/// A step that opted out of autonomy launches with an empty environment.
#[test]
fn pipeline_start_request_omits_switch_when_not_autonomous() {
    assert!(pipeline_start_request(&pipeline_launch(false))
        .env
        .is_empty());
}

/// A step of a headless flow launches a headless session; another step does not.
#[test]
fn pipeline_start_request_keeps_the_headless_launch_policy() {
    let headless = PipelineLaunch {
        headless: true,
        ..pipeline_launch(false)
    };
    assert!(pipeline_start_request(&headless).headless);
    assert!(!pipeline_start_request(&pipeline_launch(false)).headless);
}

const NATIVE_RUN_ID: &str = "run-1";
const NATIVE_STAGE_DIR: &str = "pr";
const NATIVE_VIEW_FIXTURE: &str = include_str!("../fixtures/flows/native_run_view.json");
const NATIVE_RUN_DIR_FIELD: &str = "runDir";
const NATIVE_STATUS_FIELD: &str = "status";

fn native_view(status: RunStatus, run_dir: &Path) -> NativeRunView {
    let mut value: Value = serde_json::from_str(NATIVE_VIEW_FIXTURE).unwrap();
    value[NATIVE_RUN_DIR_FIELD] = json!(run_dir.to_string_lossy());
    value[NATIVE_STATUS_FIELD] = json!(status.as_str());
    serde_json::from_value(value).unwrap()
}

/// A pending or running native run reports Running to the executor.
#[test]
fn native_run_in_flight_is_running() {
    let dir = tempfile::tempdir().unwrap();
    for status in [
        RunStatus::Pending,
        RunStatus::Running,
        RunStatus::WaitingGate,
    ] {
        assert_eq!(
            native_session_state(&native_view(status, dir.path())),
            SessionState::Running
        );
    }
}

/// A finished native run ends with its run id, run dir and the pr.json path.
#[test]
fn native_run_done_ends_with_outputs_from_the_run_dir() {
    let dir = tempfile::tempdir().unwrap();
    let stage = dir.path().join(NATIVE_STAGE_DIR);
    std::fs::create_dir_all(&stage).unwrap();
    let pr_file = stage.join(PR_FILE);
    std::fs::write(&pr_file, "{}").unwrap();
    let state = native_session_state(&native_view(RunStatus::Done, dir.path()));
    let SessionState::Ended {
        run_status,
        outputs,
    } = state
    else {
        panic!("a done run must end");
    };
    assert_eq!(run_status, PipelineRunStatus::Done);
    assert_eq!(outputs[OUTPUT_RUN_ID], json!(NATIVE_RUN_ID));
    assert_eq!(outputs[OUTPUT_PR_FILE], json!(pr_file.to_string_lossy()));
    assert!(!outputs.contains_key(OUTPUT_VERIFY));
}

#[test]
fn native_outputs_read_the_file_of_the_latest_finished_stage() {
    let dir = tempfile::tempdir().unwrap();
    for stage in ["a-review", "b-rereview"] {
        std::fs::create_dir_all(dir.path().join(stage)).unwrap();
        std::fs::write(dir.path().join(stage).join(VERIFY_FILE), "{}").unwrap();
    }
    let mut view = native_view(RunStatus::Done, dir.path());
    view.stages = serde_json::from_value(json!([
        { "name": "a-review", "status": "done", "finishedAt": "2026-10-07T00:00:01Z" },
        { "name": "b-rereview", "status": "done", "finishedAt": "2026-10-07T00:00:02Z" },
    ]))
    .unwrap();
    let SessionState::Ended { outputs, .. } = native_session_state(&view) else {
        panic!("a done run must end");
    };
    let latest = dir.path().join("b-rereview").join(VERIFY_FILE);
    assert_eq!(outputs[OUTPUT_VERIFY], json!(latest.to_string_lossy()));
}

#[test]
fn a_run_left_running_by_a_failed_session_ends_failed() {
    let running = RunStatus::Running.as_str().to_string();
    assert_eq!(
        outcome_status(running, SessionStatus::Failed),
        PipelineRunStatus::Failed
    );
}

/// Failed, paused and gated native runs end as failed; a cancelled one as cancelled.
#[test]
fn native_run_terminal_statuses_map_to_run_statuses() {
    let dir = tempfile::tempdir().unwrap();
    let expected = [
        (RunStatus::Failed, PipelineRunStatus::Failed),
        (RunStatus::Paused, PipelineRunStatus::Failed),
        (RunStatus::Cancelled, PipelineRunStatus::Cancelled),
    ];
    for (native, flow) in expected {
        match native_session_state(&native_view(native, dir.path())) {
            SessionState::Ended { run_status, .. } => assert_eq!(run_status, flow),
            other => panic!("expected Ended, got {other:?}"),
        }
    }
}

/// The origin of a flow session names the business ticket, not the execution key.
#[test]
fn pipeline_start_request_references_the_ticket_key_in_the_origin() {
    let mut launch = pipeline_launch(false);
    launch.key = "GH-12-retry".to_string();
    launch.ticket_key = "GH-12".to_string();
    let origin = pipeline_start_request(&launch).origin.expect("an origin");
    assert_eq!(origin.kind, "flow");
    assert_eq!(origin.r#ref.as_deref(), Some("GH-12"));
    assert_eq!(origin.label.as_deref(), Some(LAUNCH_STEP));
}

#[test]
fn an_action_timeout_comes_from_the_settings_when_it_runs() {
    let mut settings = aidp_core::models::system_settings::SystemSettings::default();
    settings.gateway.action_timeout_seconds = 42;
    aidp_core::settings::install(settings);
    let action = SubprocessAction::new(["x"]);
    assert_eq!(action.resolved_timeout(), Duration::from_secs(42));
    assert_eq!(
        action.timeout(Duration::from_secs(7)).resolved_timeout(),
        Duration::from_secs(7)
    );
}

/// A failed native run hands its reason to the flow; a done one carries none.
#[test]
fn native_failed_run_reports_its_reason_in_the_outputs() {
    let dir = tempfile::tempdir().unwrap();
    let mut view = native_view(RunStatus::Failed, dir.path());
    view.reason = Some(NATIVE_FAILURE_REASON.to_string());
    let SessionState::Ended { outputs, .. } = native_session_state(&view) else {
        panic!("a failed run must end");
    };
    assert_eq!(outputs[FAILURE_REASON_OUTPUT], json!(NATIVE_FAILURE_REASON));
    let mut done = native_view(RunStatus::Done, dir.path());
    done.reason = Some(NATIVE_FAILURE_REASON.to_string());
    let SessionState::Ended { outputs, .. } = native_session_state(&done) else {
        panic!("a done run must end");
    };
    assert!(!outputs.contains_key(FAILURE_REASON_OUTPUT));
}

const NATIVE_FAILURE_REASON: &str = "executor: session failed: Hermes CLI stopped answering";
const RETRY_EFFORT_HIGH: &str = "high";

/// A pipeline launch effort is forwarded to the daemon session request.
#[test]
fn pipeline_start_request_carries_the_effort() {
    assert_eq!(pipeline_start_request(&pipeline_launch(false)).effort, None);
    let mut launch = pipeline_launch(false);
    launch.effort = Some(RETRY_EFFORT_HIGH.to_string());
    assert_eq!(
        pipeline_start_request(&launch).effort.as_deref(),
        Some(RETRY_EFFORT_HIGH)
    );
}

struct HeldStdout;

impl std::io::Read for HeldStdout {
    fn read(&mut self, _buffer: &mut [u8]) -> std::io::Result<usize> {
        loop {
            std::thread::park();
        }
    }
}

struct HeldChild;

impl aidp_core::process_runner::SpawnedChild for HeldChild {
    fn take_stdout(&mut self) -> Option<Box<dyn std::io::Read + Send>> {
        Some(Box::new(HeldStdout))
    }
    fn take_stdin(&mut self) -> Option<Box<dyn std::io::Write + Send>> {
        Some(Box::new(std::io::sink()))
    }
    fn id(&self) -> Option<u32> {
        None
    }
    fn wait(&mut self) -> std::io::Result<i32> {
        Ok(0)
    }
    fn try_wait(&mut self) -> std::io::Result<Option<i32>> {
        Ok(None)
    }
    fn kill(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Spawns children that never end.
struct HeldRunner(aidp_core::process_runner::ScriptedProcessRunner);

impl aidp_core::process_runner::ProcessRunner for HeldRunner {
    fn output(&self, spec: &ProcessSpec) -> std::io::Result<std::process::Output> {
        self.0.output(spec)
    }

    fn spawn(
        &self,
        _spec: &ProcessSpec,
    ) -> std::io::Result<Box<dyn aidp_core::process_runner::SpawnedChild>> {
        Ok(Box::new(HeldChild))
    }
}

/// With no usage snapshot one dispatcher session is allowed at a time, flow launches included.
#[test]
fn rate_limit_guard_counts_the_live_dispatcher_session() {
    let directory = tempfile::tempdir().unwrap();
    let state = directory.path();
    let projects = Arc::new(aidp_gateway_sessions::projects::Projects::load(state));
    let project = projects.add(state.to_str().unwrap());
    let sessions = SessionManager::load_with_runner(
        state,
        Arc::new(aidp_gateway_base::bus::Bus::new()),
        projects,
        Arc::new(HeldRunner(Default::default())),
    );
    let guard = RateLimitGuard::new(
        sessions.clone(),
        state.join(VAULT_DIRECTORY),
        Arc::new(SystemClock),
    );
    assert!(guard.allows(LAUNCH_TEMPLATE));

    sessions
        .start(StartRequest {
            project_id: project.id,
            engine: Some("prompt".to_string()),
            prompt: Some("hello".to_string()),
            origin: Some(Origin {
                kind: "dispatcher".to_string(),
                r#ref: None,
                label: None,
            }),
            ..StartRequest::default()
        })
        .expect("the session starts");

    assert!(!guard.allows(LAUNCH_TEMPLATE));
}

const EXECUTION_KEY: &str = "LOC-7-run-a";
const SIBLING_KEY: &str = "LOC-7-run-b";
const OTHER_STEP: &str = "review";
const CANCEL_DEADLINE: Duration = Duration::from_secs(10);

/// The reconcile adopts only the live step session of its own execution, never a cancelling one.
#[test]
fn manager_sessions_adopt_only_the_live_step_session_of_the_execution() {
    let _vault_off = aidp_testkit::env_guard::EnvGuard::set("AIDP_VAULT", "off");
    let directory = tempfile::tempdir().unwrap();
    let state = directory.path();
    let worktree = state
        .join(EXECUTION_KEY)
        .join(aidp_gateway_sessions::worktrees::WORKTREE_DIR);
    std::fs::create_dir_all(&worktree).unwrap();
    let projects = Arc::new(aidp_gateway_sessions::projects::Projects::load(state));
    let project = projects.add(state.to_str().unwrap());
    let sessions = SessionManager::load_with_runner(
        state,
        Arc::new(aidp_gateway_base::bus::Bus::new()),
        projects.clone(),
        Arc::new(HeldRunner(Default::default())),
    );
    let native = aidp_gateway_runs::native_runs::NativeRunManager::new(
        aidp_gateway_runs::native_runs::NativeDeps::new(
            sessions.clone(),
            projects.clone(),
            Arc::new(aidp_gateway_base::bus::Bus::new()),
            Arc::new(AlwaysAllow),
            Arc::new(aidp_gateway_base::models::local_lock::LocalLock::default()),
            state,
            None,
        ),
    );
    let launcher = Arc::new(RunLauncher::new(sessions.clone(), native));
    let port = ManagerSessions::new(sessions.clone(), projects, launcher);
    let record = sessions
        .start(StartRequest {
            project_id: project.id,
            engine: Some("prompt".to_string()),
            prompt: Some("hello".to_string()),
            origin: Some(Origin {
                kind: OriginKind::Flow.as_str().to_string(),
                r#ref: Some(LAUNCH_KEY.to_string()),
                label: Some(LAUNCH_STEP.to_string()),
            }),
            workspace: Some(aidp_gateway_sessions::worktrees::path_workspace_request(
                &worktree,
            )),
            ..StartRequest::default()
        })
        .expect("the session starts");
    let Launch::Started(record) = record else {
        panic!("expected a started session");
    };

    assert_eq!(
        port.live_run_of(EXECUTION_KEY, LAUNCH_KEY, LAUNCH_STEP),
        Some(record.id.clone())
    );
    assert_eq!(
        port.live_run_of(EXECUTION_KEY, LAUNCH_KEY, OTHER_STEP),
        None
    );
    assert_eq!(port.live_run_of(SIBLING_KEY, LAUNCH_KEY, LAUNCH_STEP), None);

    let (canceller, id) = (sessions.clone(), record.id.clone());
    std::thread::spawn(move || canceller.cancel(&id));
    let deadline = std::time::Instant::now() + CANCEL_DEADLINE;
    while sessions.get(&record.id).expect("the record").status != SessionStatus::Cancelling {
        assert!(std::time::Instant::now() < deadline, "never cancelling");
        std::thread::yield_now();
    }
    assert_eq!(
        port.live_run_of(EXECUTION_KEY, LAUNCH_KEY, LAUNCH_STEP),
        None
    );
}

#[test]
fn retry_effort_accepts_exactly_the_effort_levels() {
    assert_eq!(
        aidp_flows::models::constants::effort::KNOWN.as_slice(),
        aidp_core::models::enums::EffortLevel::LABELS
    );
}
