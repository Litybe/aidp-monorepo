//! End-to-end native runs: the daemon drives whole pipelines through a scripted provider.

#[path = "common_native/fake_provider.rs"]
#[allow(dead_code)]
pub mod fake_provider;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use aidp_agents::models::enums::permission_mode::PermissionMode;
use aidp_agents::{
    models::{agent_handle::AgentHandle, agent_spec::AgentSpec, enums::agent_error::AgentError},
    AgentProvider, Capabilities, ProvidersConfig,
};
use aidp_core::models::enums::run_status::RunStatus;
use aidp_core::models::escalation::Escalation;
use aidp_core::process_runner::ProcessRunner;
use aidp_gateway_base::bus::Bus;
use aidp_gateway_base::models::budget_guard::AlwaysAllow;
use aidp_gateway_base::models::enums::native_stage_status::NativeStageStatus;
use aidp_gateway_base::models::enums::session_status::SessionStatus;
use aidp_gateway_base::models::local_lock::LocalLock;
use aidp_gateway_base::models::native_run_start::StartNativeRun;
use aidp_gateway_base::models::native_run_view::NativeRunView;
use aidp_gateway_base::models::workspace_lock::WorkspaceLock;
use aidp_gateway_runs::models::enums::RunMachineEvent;
use aidp_gateway_runs::native_runs::state::RunStore;
use aidp_gateway_runs::native_runs::{http_routes, NativeDeps, NativeRunManager};
use aidp_gateway_sessions::projects::Projects;
use aidp_gateway_sessions::sessions::SessionManager;
use aidp_testkit::wait::wait_until;
use aidp_testkit::{env_guard::EnvGuard, fake_git::FakeGit, temp_workspace::TempWorkspace};
use fake_provider::{Behaviour, Call, Refusal, ScriptedProvider, BLOCKING_SIGNAL, PROVIDER_ID};
use serde_json::Value;
use tiny_http::Method;

const DEV_EXEMPLE_TEMPLATE_ID: &str = "dev-exemple";
const FIXTURES_DIR: &str = "tests/fixtures/native_runs";
const CONDITIONS_TEMPLATE: &str = "conditions_loop.yaml";
const GATED_TEMPLATE: &str = "gated.yaml";
const SCOPE_TEMPLATE: &str = "out_of_scope.yaml";
const PLAN_JSON: &str = include_str!("fixtures/native_runs/dev_exemple_plan.json");
const VAULT_ENV: &str = "AIDP_VAULT";
const HOME_ENV: &str = "HOME";
const USER_PROFILE_ENV: &str = "USERPROFILE";
const FEATURE_INPUT: &str = "feature";
const PROMPT_INPUT: &str = "prompt";
const ALL_GATES: &str = "*";
const GATE_STAGE: &str = "ship";
const SHUTDOWN_TEST_TAG: &str = "native-shutdown-gate";
const SHUTDOWN_STATUS: u16 = 503;
const DRAFT_STAGE: &str = "draft";
const FINISH_STAGE: &str = "finish";
const AUTONOMY_FIXTURES_DIR: &str = "tests/fixtures/autonomy";
const AUTONOMOUS_TEMPLATE: &str = "autonomous.yaml";
const BLOCKED_REPLY: &str = include_str!("fixtures/autonomy/blocked_reply.json");
const ESCALATION_REPLY: &str = include_str!("fixtures/autonomy/escalation_reply.json");
const THREE_THREADS_REPLY: &str = include_str!("fixtures/autonomy/three_threads_reply.json");
const ASK_STAGE: &str = "ask";
const AFTER_STAGE: &str = "after";
const AUTONOMOUS_ENV: &str = "AIDP_AUTONOMOUS";
const AUTONOMOUS_ENABLED: &str = "1";
const BYPASS_MODE: &str = "bypass";
const AUTO_MODE: &str = "auto";
const DEFAULT_MODE: &str = "ask";
const EXPLICIT_PERMISSIONS_TEST: &str = "native-permissions-explicit";
const REFUSED_OVERRIDE_TEST: &str = "native-permissions-explicit-refused";
const MODEL_OVERRIDE_TEST: &str = "native-model-effort-overrides";
const HEADLESS_TEST: &str = "native-permissions-headless";
const DONT_ASK_MODE: &str = "deny_unlisted";
const MALFORMED_REPLY: &str = "not json";
const FAILED_DRAFT_SESSIONS: usize = 2;
const SESSIONS_FROM_THE_RETRY: usize = 3;
const MODEL_OVERRIDE: &str = "custom-native-model";
const EFFORT_OVERRIDE: &str = "high";
const LEGACY_PIPELINES_DIR: &str = ".aidp/pipelines";
const REPLY_REJECTED: &str = "reply rejected after one repair";
const QUESTION_ID: &str = "q1";
const QUESTION_TEXT: &str = "Which database?";
const RECOMMENDED_CHOICE: &str = "Postgres";
const RECOMMENDED_REASON: &str = "recommended";
const BLOCKED_TWICE_REASON: &str = "blocked-twice";
const RETRY_HEADING: &str = "Autonomous retry";
const MODE_KEY: &str = "mode";
const NATIVE_MODE: &str = "native";
const ORIGINAL_README: &str = "original\n";
const README: &str = "README.md";
const FORBIDDEN_FILE: &str = "forbidden.txt";
const ALLOWED_FILE: &str = "allowed/ok.txt";
const KEEP_FILE: &str = "allowed/keep.txt";
const KEEP_CONTENTS: &str = "keep
";
const SETTLE: Duration = Duration::from_secs(45);
const RUN_POLL: Duration = Duration::from_millis(10);
const APPROVE_PATH_PREFIX: &str = "/api/runs/";
const OK_STATUS: u16 = 200;
const EXTRA_STATE_KEYS: &[&str] = &[
    "mode",
    "cost",
    "plan_schedules",
    "loops",
    "approved_gates",
    "pending_gate",
    "workflow_run_id",
    "last_workflow_status",
    "composites_crossed",
    "crossed_composites",
];
const DEV_EXEMPLE_LABELS: &[&str] = &[
    "collect",
    "plan",
    "implementation#T1",
    "implementation#T2",
    "implementation",
];
const CLIENT_REQUEST_ID: &str = "ada-run-91";

#[test]
fn client_request_id_reuses_one_run_concurrently_after_restart_and_completion() {
    let harness = plain_harness(CLIENT_REQUEST_ID, |_| Behaviour::ok());
    let mut request = harness.request(&fixture(GATED_TEMPLATE), &[]);
    request.client_request_id = Some(CLIENT_REQUEST_ID.to_string());
    let run_ids = std::thread::scope(|scope| {
        let tasks: Vec<_> = (0..6)
            .map(|_| scope.spawn(|| harness.stack.manager.start(request.clone()).unwrap()))
            .collect();
        tasks
            .into_iter()
            .map(|task| task.join().unwrap())
            .collect::<Vec<_>>()
    });
    assert!(run_ids.iter().all(|run_id| run_id == &run_ids[0]));
    assert_eq!(harness.stack.manager.list().len(), 1);
    let run_id = &run_ids[0];
    assert_eq!(
        harness
            .wait_for_status(run_id, RunStatus::WaitingGate)
            .status,
        RunStatus::WaitingGate
    );
    harness.stack.manager.approve(run_id, GATE_STAGE).unwrap();
    assert_eq!(harness.finish(run_id).status, RunStatus::Done);
    let restarted = harness.restarted_stack();
    assert_eq!(restarted.manager.start(request.clone()).unwrap(), *run_id);
    let mut different = request;
    different.autonomous = true;
    let error = restarted.manager.start(different).unwrap_err();
    assert_eq!(
        aidp_gateway_base::models::api_error::ApiError::from(&error)
            .status
            .status(),
        aidp_gateway_base::models::enums::api_status::ApiStatus::Conflict.status()
    );
    assert_eq!(restarted.manager.list().len(), 1);
}

/// Records the environment and launch tail of every session, then delegates to the scripted provider.
struct SpyProvider {
    inner: Arc<ScriptedProvider>,
    specs: Mutex<Vec<AgentSpec>>,
}

impl AgentProvider for SpyProvider {
    fn id(&self) -> &str {
        self.inner.id()
    }

    fn capabilities(&self) -> Capabilities {
        self.inner.capabilities()
    }

    fn start(&self, spec: AgentSpec) -> Result<AgentHandle, AgentError> {
        self.specs.lock().unwrap().push(spec.clone());
        self.inner.start(spec)
    }
}

struct Stack {
    sessions: Arc<SessionManager>,
    manager: Arc<NativeRunManager>,
}

struct Harness {
    provider: Arc<ScriptedProvider>,
    spy: Arc<SpyProvider>,
    projects: Arc<Projects>,
    bus: Arc<Bus>,
    project_id: String,
    state_dir: PathBuf,
    workspace: PathBuf,
    stack: Stack,
    git: Arc<FakeGit>,
    _root: TempWorkspace,
    _env: EnvGuard,
}

fn init_workspace(directory: &Path) -> Arc<FakeGit> {
    std::fs::create_dir_all(directory).unwrap();
    let git = Arc::new(FakeGit::new());
    git.seed(
        directory,
        None,
        "main",
        &[(README, ORIGINAL_README), (KEEP_FILE, KEEP_CONTENTS)],
    );
    git
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(FIXTURES_DIR)
        .join(name)
}

fn autonomy_template() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(AUTONOMY_FIXTURES_DIR)
        .join(AUTONOMOUS_TEMPLATE)
}

fn dev_exemple_template() -> PathBuf {
    aidp_testkit::fixtures::template(DEV_EXEMPLE_TEMPLATE_ID)
}

fn build_stack(
    state_dir: &Path,
    bus: &Arc<Bus>,
    projects: &Arc<Projects>,
    provider: &Arc<SpyProvider>,
    git: Arc<FakeGit>,
) -> Stack {
    let lock = Arc::new(LocalLock::default());
    build_stack_with_lock(state_dir, bus, projects, provider, git, lock)
}

fn build_stack_with_lock(
    state_dir: &Path,
    bus: &Arc<Bus>,
    projects: &Arc<Projects>,
    provider: &Arc<SpyProvider>,
    git: Arc<FakeGit>,
    lock: Arc<dyn WorkspaceLock>,
) -> Stack {
    let runner: Arc<dyn ProcessRunner> = git.clone();
    let sessions =
        SessionManager::load_with_runner(state_dir, bus.clone(), projects.clone(), runner)
            .with_provider(PROVIDER_ID, provider.clone())
            .with_providers_config(ProvidersConfig::default());
    let mut deps = NativeDeps::new(
        sessions.clone(),
        projects.clone(),
        bus.clone(),
        Arc::new(AlwaysAllow),
        lock,
        state_dir,
        None,
    )
    .with_git(git.clone(), git);
    deps.poll_interval = RUN_POLL;
    Stack {
        sessions,
        manager: NativeRunManager::new(deps),
    }
}

impl Harness {
    fn new(tag: &str, provider: Arc<ScriptedProvider>) -> Harness {
        let root = TempWorkspace::new(tag);
        let vault = root.child("vault");
        let home = root.child("home");
        let workspace = root.child("workspace");
        let state_dir = root.state_dir().to_path_buf();
        for directory in [&vault, &home, &state_dir] {
            std::fs::create_dir_all(directory).unwrap();
        }
        let git = init_workspace(&workspace);
        let env = EnvGuard::with(&[
            (VAULT_ENV, Some(vault.to_str().unwrap())),
            (HOME_ENV, Some(home.to_str().unwrap())),
            (USER_PROFILE_ENV, Some(home.to_str().unwrap())),
        ]);
        let projects = Arc::new(Projects::load(&state_dir));
        let project_id = projects.add(workspace.to_str().unwrap()).id;
        let bus = Arc::new(Bus::new());
        let spy = Arc::new(SpyProvider {
            inner: provider.clone(),
            specs: Mutex::new(Vec::new()),
        });
        let stack = build_stack(&state_dir, &bus, &projects, &spy, git.clone());
        Harness {
            provider,
            spy,
            projects,
            bus,
            project_id,
            state_dir,
            workspace,
            stack,
            git,
            _root: root,
            _env: env,
        }
    }

    fn restarted_stack(&self) -> Stack {
        build_stack(
            &self.state_dir,
            &self.bus,
            &self.projects,
            &self.spy,
            self.git.clone(),
        )
    }

    fn request(&self, template: &Path, auto_approve: &[&str]) -> StartNativeRun {
        StartNativeRun {
            project_id: self.project_id.clone(),
            template_id: template.to_string_lossy().to_string(),
            inputs: run_inputs(),
            provider: Some(PROVIDER_ID.to_string()),
            auto_approve_gates: auto_approve.iter().map(|gate| gate.to_string()).collect(),
            ..StartNativeRun::default()
        }
    }

    fn start_autonomous(&self, template: &Path) -> String {
        let request = StartNativeRun {
            autonomous: true,
            ..self.request(template, &[])
        };
        self.stack
            .manager
            .start(request)
            .expect("the autonomous run starts")
    }

    fn start(&self, template: &Path, auto_approve: &[&str]) -> String {
        self.stack
            .manager
            .start(self.request(template, auto_approve))
            .expect("the run starts")
    }

    fn view(&self, run_id: &str) -> NativeRunView {
        self.stack.manager.get(run_id).expect("the run exists")
    }

    fn finish(&self, run_id: &str) -> NativeRunView {
        self.stack
            .manager
            .wait_for(run_id, SETTLE)
            .expect("the run exists")
    }

    fn wait_for_status(&self, run_id: &str, status: RunStatus) -> NativeRunView {
        wait_until("the run status", SETTLE, || {
            self.view(run_id).status == status
        });
        self.view(run_id)
    }

    fn wait_for_session(&self, run_id: &str, label: &str) {
        wait_until("a running session", SETTLE, || {
            self.view(run_id).stage(label).is_some_and(|row| {
                row.status == NativeStageStatus::Running && !row.session_ids.is_empty()
            })
        });
    }

    fn state_json(&self, run_id: &str) -> Value {
        aidp_core::run::testing::stored_state_json(&self.view(run_id).run_dir, run_id)
    }
}

fn run_inputs() -> BTreeMap<String, Value> {
    BTreeMap::from([
        (FEATURE_INPUT.to_string(), Value::from("native-feature")),
        (PROMPT_INPUT.to_string(), Value::from("say hello")),
    ])
}

fn dev_exemple_behaviour(call: &Call) -> Behaviour {
    match call.label.as_str() {
        "implementation#T1" => Behaviour::ok().write("src/greeting.txt", "hello\n"),
        "implementation#T2" => Behaviour::ok().write("tests/greeting_check.txt", "hello\n"),
        _ => Behaviour::ok(),
    }
}

fn dev_exemple_harness(tag: &str) -> Harness {
    Harness::new(
        tag,
        ScriptedProvider::new(Some(PLAN_JSON), dev_exemple_behaviour),
    )
}

fn plain_harness(
    tag: &str,
    decide: impl Fn(&Call) -> Behaviour + Send + Sync + 'static,
) -> Harness {
    Harness::new(tag, ScriptedProvider::new(None, decide))
}

fn run_dev_exemple(harness: &Harness) -> String {
    let run_id = harness.start(&dev_exemple_template(), &[]);
    let view = harness.finish(&run_id);
    assert_done(&view);
    run_id
}

fn state_keys(state: &Value) -> BTreeSet<String> {
    state.as_object().unwrap().keys().cloned().collect()
}

fn workflow_state(harness: &Harness) -> Value {
    let vault = aidp_core::vault::resolve_global();
    let ports = aidp_core::models::run_state::RunPorts {
        clock: &aidp_core::clock::SystemClock,
        ids: &aidp_core::id::SystemIdGen,
        git: harness.git.as_ref(),
        prices: &aidp_core::cost::PriceTable::from_env_or_embedded(),
        usage: &aidp_core::models::no_usage::NoUsage,
        runner: harness.git.as_ref(),
    };
    let state = aidp_core::run::init_with(
        &dev_exemple_template(),
        &harness.workspace,
        serde_json::to_value(run_inputs()).unwrap(),
        vault.as_ref(),
        &ports,
    )
    .expect("workflow-mode init");
    aidp_core::run::testing::stored_state_json(&state.run_dir, &state.run_id)
}

fn row_status(view: &NativeRunView, name: &str) -> NativeStageStatus {
    view.stage(name)
        .unwrap_or_else(|| panic!("no row {name}"))
        .status
}

fn describe(view: &NativeRunView) -> String {
    let rows: Vec<String> = view
        .stages
        .iter()
        .map(|row| format!("{}={:?}({:?})", row.name, row.status, row.reason))
        .collect();
    format!(
        "{:?} {:?} rows: {}",
        view.status,
        view.reason,
        rows.join(", ")
    )
}

fn assert_done(view: &NativeRunView) {
    assert_eq!(view.status, RunStatus::Done, "{}", describe(view));
}

#[test]
fn ac1_dev_exemple_runs_one_session_per_plan_task_in_order() {
    let harness = dev_exemple_harness("native-ac1");
    let run_id = run_dev_exemple(&harness);
    let view = harness.view(&run_id);

    assert_eq!(harness.provider.labels(), DEV_EXEMPLE_LABELS);
    for name in DEV_EXEMPLE_LABELS {
        assert_eq!(
            row_status(&view, name),
            NativeStageStatus::Done,
            "row {name}"
        );
    }
    assert!(harness.workspace.join("src/greeting.txt").is_file());
    assert!(harness.workspace.join("tests/greeting_check.txt").is_file());
}

#[test]
fn a_run_seen_final_is_never_listed_as_unsettled_again() {
    let harness = dev_exemple_harness("native-unsettled");
    let run_id = run_dev_exemple(&harness);
    let restarted = harness.restarted_stack();

    let first = restarted.manager.list_unsettled();
    assert!(first.open.is_empty());
    assert_eq!(first.newly_settled.len(), 1);
    assert_eq!(first.newly_settled[0].run_id, run_id);

    let second = restarted.manager.list_unsettled();
    assert!(second.open.is_empty());
    assert!(second.newly_settled.is_empty());
    let listed: Vec<String> = restarted
        .manager
        .list()
        .into_iter()
        .map(|view| view.run_id)
        .collect();
    assert_eq!(listed, vec![run_id]);
}

#[test]
fn ac1_native_run_state_has_the_keys_of_a_workflow_run_state() {
    let harness = dev_exemple_harness("native-ac1-keys");
    let run_id = run_dev_exemple(&harness);
    let native = harness.state_json(&run_id);
    let workflow = workflow_state(&harness);

    assert_eq!(native[MODE_KEY], NATIVE_MODE);
    assert!(workflow.get(MODE_KEY).is_none());
    let native_keys = state_keys(&native);
    let workflow_keys = state_keys(&workflow);
    let missing: Vec<_> = workflow_keys.difference(&native_keys).collect();
    assert!(missing.is_empty(), "keys lost in native mode: {missing:?}");
    let unexpected: Vec<_> = native_keys
        .difference(&workflow_keys)
        .filter(|key| !EXTRA_STATE_KEYS.contains(&key.as_str()))
        .collect();
    assert!(
        unexpected.is_empty(),
        "unexpected native keys: {unexpected:?}"
    );
}

#[test]
fn ac2_invalid_reply_is_repaired_by_one_relaunch() {
    let harness = plain_harness("native-ac2-repair", |call| {
        if call.label == "draft" && call.nth == 1 {
            Behaviour::raw("this is not json")
        } else {
            Behaviour::ok()
        }
    });
    let run_id = harness.start(&fixture(GATED_TEMPLATE), &[ALL_GATES]);
    let view = harness.finish(&run_id);

    assert_done(&view);
    assert_eq!(harness.provider.count("draft"), 2);
    assert_eq!(view.stage("draft").unwrap().attempts, 2);
    assert!(harness.provider.calls()[1].prompt.contains("rejected"));
}

#[test]
fn ac2_repair_resumes_the_failed_session_with_only_the_error() {
    let harness = plain_harness("native-ac2-resume", |call| {
        if call.label == "draft" && call.nth == 1 {
            Behaviour::raw("this is not json")
        } else {
            Behaviour::ok()
        }
    });
    let run_id = harness.start(&fixture(GATED_TEMPLATE), &[ALL_GATES]);
    let view = harness.finish(&run_id);

    assert_done(&view);
    let calls = harness.provider.calls();
    let draft: Vec<_> = calls.iter().filter(|call| call.label == "draft").collect();
    assert_eq!(draft.len(), 2);
    assert!(draft[0].prompt.contains("AIDP_STAGE="));
    assert!(draft[1].prompt.contains("rejected"));
    assert!(!draft[1].prompt.contains("AIDP_STAGE="));
}

#[test]
fn ac2_second_invalid_reply_fails_the_stage_with_a_reason() {
    let harness = plain_harness("native-ac2-fail", |call| {
        if call.label == "draft" {
            Behaviour::raw("still not json")
        } else {
            Behaviour::ok()
        }
    });
    let run_id = harness.start(&fixture(GATED_TEMPLATE), &[ALL_GATES]);
    let view = harness.finish(&run_id);

    assert_eq!(view.status, RunStatus::Paused);
    let row = view.stage("draft").unwrap();
    assert_eq!(row.status, NativeStageStatus::Failed);
    assert!(row
        .reason
        .as_deref()
        .unwrap_or_default()
        .contains("reply rejected after one repair"));
    assert_eq!(harness.provider.count("draft"), 2);
    assert_eq!(harness.provider.count(GATE_STAGE), 0);
}

fn loop_behaviour(
    initially_blocking: bool,
    fix_converges: bool,
) -> impl Fn(&Call) -> Behaviour + Send + Sync + 'static {
    move |call| match call.label.as_str() {
        "review" => Behaviour::ok().signal(BLOCKING_SIGNAL, Value::Bool(initially_blocking)),
        "rereview" => Behaviour::ok().signal(BLOCKING_SIGNAL, Value::Bool(!fix_converges)),
        _ => Behaviour::ok(),
    }
}

#[test]
fn ac3_false_conditions_skip_stages_and_the_loop_stops_at_its_condition() {
    let harness = plain_harness("native-ac3-converge", loop_behaviour(true, true));
    let run_id = harness.start(&fixture(CONDITIONS_TEMPLATE), &[]);
    let view = harness.finish(&run_id);

    assert_done(&view);
    for skipped in ["static_off", "deep_scan"] {
        let row = view.stage(skipped).unwrap();
        assert_eq!(row.status, NativeStageStatus::Skipped, "row {skipped}");
        assert!(!row.reason.as_deref().unwrap_or_default().is_empty());
        assert_eq!(harness.provider.count(skipped), 0);
    }
    assert_eq!(harness.provider.count("refix"), 1);
    assert_eq!(harness.provider.count("rereview"), 1);
    assert_eq!(
        row_status(&view, "correction_loop"),
        NativeStageStatus::Done
    );
}

#[test]
fn ac3_loop_without_blocking_findings_never_enters() {
    let harness = plain_harness("native-ac3-clean", loop_behaviour(false, true));
    let run_id = harness.start(&fixture(CONDITIONS_TEMPLATE), &[]);
    let view = harness.finish(&run_id);

    assert_done(&view);
    assert_eq!(harness.provider.count("refix"), 0);
}

#[test]
fn ac3_loop_stops_at_max_iterations_and_pauses() {
    let harness = plain_harness("native-ac3-max", loop_behaviour(true, false));
    let run_id = harness.start(&fixture(CONDITIONS_TEMPLATE), &[]);
    let view = harness.finish(&run_id);

    assert_eq!(view.status, RunStatus::Paused);
    assert!(view
        .reason
        .as_deref()
        .unwrap_or_default()
        .contains("did not converge"));
    assert_eq!(harness.provider.count("refix"), 2);
    assert_eq!(harness.provider.count("rereview"), 2);
}

#[test]
fn exhausted_loop_with_on_exhausted_continue_lets_the_run_finish() {
    let harness = plain_harness("native-ac3-continue", loop_behaviour(true, false));
    let run_id = harness.start(&fixture("conditions_loop_continue.yaml"), &[]);
    let view = harness.finish(&run_id);

    assert_done(&view);
    assert_eq!(harness.provider.count("refix"), 2);
    assert_eq!(harness.provider.count("rereview"), 2);
    assert_eq!(harness.provider.count("report"), 1);
}

#[test]
fn ac4_gate_waits_then_resumes_on_approval() {
    let harness = plain_harness("native-ac4-gate", |_| Behaviour::ok());
    let run_id = harness.start(&fixture(GATED_TEMPLATE), &[]);
    let waiting = harness.wait_for_status(&run_id, RunStatus::WaitingGate);

    assert_eq!(waiting.pending_gate.as_deref(), Some(GATE_STAGE));
    assert_eq!(row_status(&waiting, "draft"), NativeStageStatus::Done);
    assert_eq!(harness.provider.count(GATE_STAGE), 0);

    harness.stack.manager.approve(&run_id, GATE_STAGE).unwrap();
    let view = harness.finish(&run_id);
    assert_done(&view);
    assert_eq!(harness.provider.count(GATE_STAGE), 1);
    assert_eq!(harness.provider.count("finish"), 1);
    assert!(view.pending_gate.is_none());
}

#[test]
fn ac4_gate_is_approved_through_the_http_route() {
    let harness = plain_harness("native-ac4-http", |_| Behaviour::ok());
    let run_id = harness.start(&fixture(GATED_TEMPLATE), &[]);
    harness.wait_for_status(&run_id, RunStatus::WaitingGate);

    let path = format!("{APPROVE_PATH_PREFIX}{run_id}/stages/{GATE_STAGE}/approve");
    let reply = http_routes::handle(&harness.stack.manager, &Method::Post, &path, &Value::Null)
        .expect("the route exists");
    assert_eq!(reply.status, OK_STATUS);

    let view = harness.finish(&run_id);
    assert_done(&view);
    assert_eq!(harness.provider.count(GATE_STAGE), 1);
}

#[test]
fn ac4_auto_approved_gates_are_traversed() {
    for auto in [vec![GATE_STAGE], vec![ALL_GATES]] {
        let harness = plain_harness("native-ac4-auto", |_| Behaviour::ok());
        let run_id = harness.start(&fixture(GATED_TEMPLATE), &auto);
        let view = harness.finish(&run_id);

        assert_done(&view);
        assert!(view.pending_gate.is_none());
        assert_eq!(harness.provider.count("finish"), 1);
    }
}

#[test]
fn shutdown_joins_gated_executors_and_preserves_restart_state() {
    let harness = plain_harness(SHUTDOWN_TEST_TAG, |_| Behaviour::ok());
    let run_id = harness.start(&fixture(GATED_TEMPLATE), &[]);
    harness.wait_for_status(&run_id, RunStatus::WaitingGate);
    let before = harness.state_json(&run_id);
    let stopped_at = Instant::now();
    harness.stack.manager.shutdown();
    assert!(stopped_at.elapsed() < SETTLE);
    assert_eq!(harness.state_json(&run_id), before);
    assert_eq!(harness.view(&run_id).status, RunStatus::WaitingGate);
    let reply = http_routes::handle(
        &harness.stack.manager,
        &Method::Post,
        &format!("{APPROVE_PATH_PREFIX}{run_id}/stages/{GATE_STAGE}/approve"),
        &Value::Null,
    )
    .unwrap();
    assert_eq!(reply.status, SHUTDOWN_STATUS);
    assert!(harness
        .stack
        .manager
        .start(harness.request(&fixture(GATED_TEMPLATE), &[]))
        .is_err());
    assert_eq!(harness.stack.manager.resume_all(), 0);
    let restarted = harness.restarted_stack();
    assert_eq!(restarted.manager.resume_all(), 1);
    wait_until(GATE_STAGE, SETTLE, || {
        restarted.manager.get(&run_id).unwrap().status == RunStatus::WaitingGate
    });
    restarted.manager.approve(&run_id, GATE_STAGE).unwrap();
    let completed = restarted.manager.wait_for(&run_id, SETTLE).unwrap();
    assert_done(&completed);
    assert_eq!(harness.provider.count(DRAFT_STAGE), 1);
    assert_eq!(harness.provider.count(FINISH_STAGE), 1);
    restarted.manager.shutdown();
}

#[test]
fn ac5_restart_relaunches_the_running_stage_once_and_replays_nothing() {
    let harness = plain_harness("native-ac5", |call| {
        if call.label == "finish" && call.nth == 1 {
            Behaviour::hang()
        } else {
            Behaviour::ok()
        }
    });
    let run_id = harness.start(&fixture(GATED_TEMPLATE), &[ALL_GATES]);
    harness.wait_for_session(&run_id, "finish");
    let interrupted = harness.view(&run_id).stage("finish").unwrap().session_ids[0].clone();

    let restarted = harness.restarted_stack();
    assert_eq!(restarted.manager.resume_all(), 1);
    let view = restarted
        .manager
        .wait_for(&run_id, SETTLE)
        .expect("the run is known after the restart");

    assert_done(&view);
    assert_eq!(harness.provider.count("draft"), 1);
    assert_eq!(harness.provider.count(GATE_STAGE), 1);
    assert_eq!(harness.provider.count("finish"), 2);
    let relaunch = &harness.provider.calls()[3];
    assert_eq!(relaunch.label, "finish");
    assert!(relaunch.prompt.contains("Resumption"));
    let finish = view.stage("finish").unwrap();
    assert!(finish.resumed);
    assert_eq!(finish.attempts, 2);
    assert_eq!(
        restarted.sessions.get(&interrupted).unwrap().status,
        SessionStatus::Orphaned
    );
}

#[test]
fn ac6_cancel_stops_every_session_and_marks_the_run_cancelled() {
    let harness = plain_harness("native-ac6", |call| {
        if call.label == "draft" {
            Behaviour::hang()
        } else {
            Behaviour::ok()
        }
    });
    let run_id = harness.start(&fixture(GATED_TEMPLATE), &[ALL_GATES]);
    harness.wait_for_session(&run_id, "draft");

    harness.stack.manager.cancel(&run_id).unwrap();
    let view = harness.finish(&run_id);

    assert_eq!(view.status, RunStatus::Cancelled);
    assert_eq!(row_status(&view, "draft"), NativeStageStatus::Cancelled);
    assert_eq!(harness.provider.count(GATE_STAGE), 0);
    let session_ids = view.session_ids();
    assert!(!session_ids.is_empty());
    wait_until("the sessions to stop", SETTLE, || {
        session_ids.iter().all(|id| {
            harness
                .stack
                .sessions
                .get(id)
                .is_some_and(|record| record.status == SessionStatus::Cancelled)
        })
    });
}

fn read_workspace_file(harness: &Harness, relative_path: &str) -> String {
    std::fs::read_to_string(harness.workspace.join(relative_path))
        .unwrap()
        .replace("\r\n", "\n")
}

#[test]
fn ac7_out_of_scope_writes_are_restored_and_fail_the_stage() {
    let harness = plain_harness("native-ac7", |_| {
        Behaviour::ok()
            .write(ALLOWED_FILE, "inside\n")
            .write(FORBIDDEN_FILE, "outside\n")
            .write(README, "tampered\n")
    });
    let run_id = harness.start(&fixture(SCOPE_TEMPLATE), &[]);
    let view = harness.finish(&run_id);

    assert_eq!(view.status, RunStatus::Paused);
    let row = view.stage("edit").unwrap();
    assert_eq!(row.status, NativeStageStatus::Failed);
    let reason = row.reason.clone().unwrap_or_default();
    assert!(reason.contains("outside its scope"), "reason: {reason}");
    assert!(reason.contains(FORBIDDEN_FILE) && reason.contains(README));
    assert!(!harness.workspace.join(FORBIDDEN_FILE).exists());
    assert_eq!(read_workspace_file(&harness, README), ORIGINAL_README);
    assert_eq!(read_workspace_file(&harness, ALLOWED_FILE), "inside\n");
}

#[test]
fn ac8_every_stage_carries_its_cost_in_run_state() {
    let harness = dev_exemple_harness("native-ac8");
    let run_id = run_dev_exemple(&harness);
    let state = harness.state_json(&run_id);

    let stages = state["stages"].as_array().unwrap();
    for name in ["collect", "plan", "implementation"] {
        let stage = stages.iter().find(|stage| stage["name"] == name).unwrap();
        let usage = &stage["usage"];
        assert!(
            usage["output"].as_u64().unwrap_or(0) > 0,
            "usage of {name}: {usage}"
        );
        assert!(usage["cost_usd"].is_number(), "cost of {name}: {usage}");
    }
    assert!(state["cost"]["total_usd"].as_f64().unwrap_or(0.0) > 0.0);
}

#[test]
fn ac9_every_row_has_a_session_the_session_manager_resolves() {
    let harness = dev_exemple_harness("native-ac9");
    let run_id = run_dev_exemple(&harness);
    let view = harness.view(&run_id);

    assert_eq!(view.session_ids().len(), DEV_EXEMPLE_LABELS.len());
    for row in view
        .stages
        .iter()
        .filter(|row| row.status == NativeStageStatus::Done)
    {
        assert!(
            !row.session_ids.is_empty(),
            "row {} has no session",
            row.name
        );
        for id in &row.session_ids {
            let record = harness
                .stack
                .sessions
                .get(id)
                .unwrap_or_else(|| panic!("session {id} of {} is unknown", row.name));
            assert_eq!(record.origin.kind, "run");
            assert_eq!(record.origin.r#ref.as_deref(), Some(run_id.as_str()));
            assert_eq!(record.origin.label.as_deref(), Some(row.name.as_str()));
        }
    }
}

/// Blocks the `ask` stage on its first launch with the question fixture, then lets it complete.
fn blocks_once(call: &Call) -> Behaviour {
    if call.label == ASK_STAGE && call.nth == 1 {
        Behaviour::raw(BLOCKED_REPLY)
    } else {
        Behaviour::ok()
    }
}

/// Blocks the `ask` stage on every launch.
fn blocks_always(call: &Call) -> Behaviour {
    if call.label == ASK_STAGE {
        Behaviour::raw(BLOCKED_REPLY)
    } else {
        Behaviour::ok()
    }
}

/// Replies to the `ask` stage with `reply` and lets every other stage complete.
fn replies_with(reply: &'static str) -> impl Fn(&Call) -> Behaviour + Send + Sync + 'static {
    move |call| {
        if call.label == ASK_STAGE {
            Behaviour::raw(reply)
        } else {
            Behaviour::ok()
        }
    }
}

/// The escalations a fixture reply declares, tagged with the stage that replied.
fn expected_escalations(reply: &str) -> Vec<Escalation> {
    let parsed: Value = serde_json::from_str(reply).unwrap();
    let entries = parsed["signals"]["escalations"].clone();
    let mut escalations: Vec<Escalation> = serde_json::from_value(entries).unwrap();
    for escalation in &mut escalations {
        escalation.stage = ASK_STAGE.to_string();
    }
    escalations
}

#[test]
fn autonomy_session_env_carries_the_switch_and_the_launch_lets_the_stage_agent_ask() {
    let harness = plain_harness("native-auto-env", |_| Behaviour::ok());
    let run_id = harness.start_autonomous(&autonomy_template());
    assert_done(&harness.finish(&run_id));

    let specs = harness.spy.specs.lock().unwrap();
    assert_eq!(specs.len(), 2);
    for spec in specs.iter() {
        assert_eq!(
            spec.env.get(AUTONOMOUS_ENV).map(String::as_str),
            Some(AUTONOMOUS_ENABLED)
        );
        assert!(spec.autonomous);
        assert!(spec.ask_questions);
    }
}

#[test]
fn autonomy_is_absent_from_a_run_that_is_not_autonomous() {
    let harness = plain_harness("native-auto-off", |_| Behaviour::ok());
    let run_id = harness.start(&autonomy_template(), &[]);
    assert_done(&harness.finish(&run_id));

    let specs = harness.spy.specs.lock().unwrap();
    assert_eq!(specs.len(), 2);
    for spec in specs.iter() {
        assert!(!spec.env.contains_key(AUTONOMOUS_ENV));
        assert!(!spec.autonomous);
    }
}

#[test]
fn autonomy_open_question_is_auto_answered_and_journaled_in_the_run_view() {
    let harness = plain_harness("native-auto-journal", blocks_once);
    let run_id = harness.start_autonomous(&autonomy_template());
    let view = harness.finish(&run_id);

    assert_done(&view);
    assert_eq!(harness.provider.count(ASK_STAGE), 2);
    assert_eq!(view.assumptions.len(), 1);
    let assumption = &view.assumptions[0];
    assert_eq!(assumption.stage, ASK_STAGE);
    assert_eq!(assumption.question_id.as_deref(), Some(QUESTION_ID));
    assert_eq!(assumption.question.as_deref(), Some(QUESTION_TEXT));
    assert_eq!(assumption.choice, RECOMMENDED_CHOICE);
    assert_eq!(assumption.reason, RECOMMENDED_REASON);
    assert!(assumption.auto_answered);
}

#[test]
fn autonomy_retry_prompt_lists_the_answer_with_its_question_and_choice() {
    let harness = plain_harness("native-auto-retry", blocks_once);
    let run_id = harness.start_autonomous(&autonomy_template());
    assert_done(&harness.finish(&run_id));

    let retry = harness
        .provider
        .calls()
        .into_iter()
        .filter(|call| call.label == ASK_STAGE)
        .nth(1)
        .expect("the stage is relaunched once");
    let expected = format!("- {QUESTION_ID} {QUESTION_TEXT} -> {RECOMMENDED_CHOICE}");
    assert!(retry.prompt.contains(RETRY_HEADING), "{}", retry.prompt);
    assert!(retry.prompt.contains(&expected), "{}", retry.prompt);
}

#[test]
fn autonomy_escalation_completes_the_stage_without_pausing_the_run() {
    let harness = plain_harness("native-auto-escalation", replies_with(ESCALATION_REPLY));
    let run_id = harness.start_autonomous(&autonomy_template());
    let view = harness.finish(&run_id);

    assert_done(&view);
    assert_eq!(harness.provider.count(ASK_STAGE), 1);
    assert_eq!(harness.provider.count(AFTER_STAGE), 1);
    assert_eq!(row_status(&view, ASK_STAGE), NativeStageStatus::Done);
    assert!(view.assumptions.is_empty());
    assert_eq!(view.escalations, expected_escalations(ESCALATION_REPLY));
}

#[test]
fn autonomy_stage_blocked_twice_fails_with_the_blocked_twice_reason() {
    let harness = plain_harness("native-auto-twice", blocks_always);
    let run_id = harness.start_autonomous(&autonomy_template());
    let view = harness.finish(&run_id);

    assert_eq!(view.status, RunStatus::Paused, "{}", describe(&view));
    let row = view.stage(ASK_STAGE).unwrap();
    assert_eq!(row.status, NativeStageStatus::Failed);
    assert_eq!(row.reason.as_deref(), Some(BLOCKED_TWICE_REASON));
    assert_eq!(harness.provider.count(ASK_STAGE), 2);
    assert_eq!(harness.provider.count(AFTER_STAGE), 0);
}

#[test]
fn autonomy_three_thread_run_with_one_open_thread_completes_without_escalation() {
    let harness = plain_harness("native-auto-threads", replies_with(THREE_THREADS_REPLY));
    let run_id = harness.start_autonomous(&autonomy_template());
    let view = harness.finish(&run_id);

    assert_done(&view);
    assert_eq!(row_status(&view, ASK_STAGE), NativeStageStatus::Done);
    assert_eq!(row_status(&view, AFTER_STAGE), NativeStageStatus::Done);
    assert_eq!(harness.provider.count(ASK_STAGE), 1);
    assert_eq!(view.escalations, expected_escalations(THREE_THREADS_REPLY));
}

/// The permission mode each launched session asked for, in launch order.
fn asked_modes(harness: &Harness) -> Vec<String> {
    let specs = harness.spy.specs.lock().unwrap();
    specs
        .iter()
        .map(|spec| spec.permission_mode.as_wire_str().to_string())
        .collect()
}

/// The directories one launch listed as extra.
fn added_dirs(spec: &AgentSpec) -> Vec<String> {
    spec.add_dirs
        .iter()
        .map(|directory| directory.to_string_lossy().to_string())
        .collect()
}

#[test]
fn permissions_stage_sessions_ask_for_bypass_and_may_use_the_run_directory() {
    let harness = dev_exemple_harness("native-permissions-default");
    let run_id = run_dev_exemple(&harness);
    let run_dir = harness.view(&run_id).run_dir.to_string_lossy().to_string();

    let modes = asked_modes(&harness);
    assert_eq!(modes.len(), DEV_EXEMPLE_LABELS.len());
    assert!(modes.iter().all(|mode| mode == BYPASS_MODE), "{modes:?}");
    for spec in harness.spy.specs.lock().unwrap().iter() {
        assert_eq!(added_dirs(spec), vec![run_dir.clone()]);
    }
}

#[test]
fn permissions_a_refused_bypass_falls_back_once_for_the_whole_run() {
    let harness = dev_exemple_harness("native-permissions-fallback");
    harness.provider.refuse(Refusal {
        shown: DEFAULT_MODE.to_string(),
        bypass_only: true,
    });
    let run_id = run_dev_exemple(&harness);
    let view = harness.view(&run_id);

    let modes = asked_modes(&harness);
    assert_eq!(modes.len(), DEV_EXEMPLE_LABELS.len() + 1, "{modes:?}");
    assert_eq!(modes[0], BYPASS_MODE);
    assert!(
        modes[1..].iter().all(|mode| mode == AUTO_MODE),
        "bypass is asked once, then never again: {modes:?}"
    );
    let collect = view.stage("collect").expect("the collect row");
    assert_eq!(collect.session_ids.len(), 2);
    let refused = harness
        .stack
        .sessions
        .get(&collect.session_ids[0])
        .expect("the refused session is kept");
    assert_eq!(refused.status, SessionStatus::Cancelled);
}

#[test]
fn permissions_a_refused_fallback_names_both_modes_in_the_failure() {
    let harness = plain_harness("native-permissions-refused", |call| {
        if call.label == "draft" {
            Behaviour::raw("not json")
        } else {
            Behaviour::ok()
        }
    });
    harness.provider.refuse(Refusal {
        shown: DEFAULT_MODE.to_string(),
        bypass_only: false,
    });
    let run_id = harness.start(&fixture(GATED_TEMPLATE), &[ALL_GATES]);
    let view = harness.finish(&run_id);

    assert_eq!(view.status, RunStatus::Paused, "{}", describe(&view));
    let reason = view
        .stage("draft")
        .unwrap()
        .reason
        .clone()
        .unwrap_or_default();
    assert!(reason.contains(REPLY_REJECTED), "{reason}");
    assert!(
        reason.contains(&format!(
            "`{DEFAULT_MODE}` permission mode instead of `{AUTO_MODE}`"
        )),
        "{reason}"
    );
}

#[test]
fn permissions_explicit_modes_are_used_on_every_stage_and_persisted() {
    for mode in PermissionMode::ALL {
        let harness = plain_harness(EXPLICIT_PERMISSIONS_TEST, |_| Behaviour::ok());
        let mut request = harness.request(&fixture(GATED_TEMPLATE), &[ALL_GATES]);
        request.permission_mode = Some(mode.as_wire_str().to_string());
        let run_id = harness.stack.manager.start(request).unwrap();
        let view = harness.finish(&run_id);
        assert_done(&view);
        assert_eq!(
            view.request.permission_mode.as_deref(),
            Some(mode.as_wire_str())
        );
        let modes = asked_modes(&harness);
        assert!(!modes.is_empty());
        assert!(
            modes.iter().all(|asked| asked == mode.as_wire_str()),
            "{modes:?}"
        );
    }
}

#[test]
fn permissions_explicit_refusal_never_relaunches_with_fallback() {
    let harness = plain_harness(REFUSED_OVERRIDE_TEST, |_| Behaviour::ok());
    harness.provider.refuse(Refusal {
        shown: BYPASS_MODE.to_string(),
        bypass_only: false,
    });
    let mut request = harness.request(&fixture(GATED_TEMPLATE), &[ALL_GATES]);
    request.permission_mode = Some(PermissionMode::Default.as_wire_str().to_string());
    let run_id = harness.stack.manager.start(request).unwrap();
    let view = harness.finish(&run_id);
    assert_eq!(view.status, RunStatus::Failed);
    assert_eq!(asked_modes(&harness), vec![DEFAULT_MODE.to_string()]);
    assert_eq!(view.stage("draft").unwrap().session_ids.len(), 1);
    assert!(view
        .reason
        .as_deref()
        .unwrap_or_default()
        .contains(aidp_gateway_runs::models::constants::native_permissions::REFUSED_OVERRIDE));
}

#[test]
fn native_model_effort_and_policy_overrides_reach_every_stage() {
    let harness = plain_harness(MODEL_OVERRIDE_TEST, |_| Behaviour::ok());
    let mut request = harness.request(&fixture(GATED_TEMPLATE), &[ALL_GATES]);
    request.model = Some(MODEL_OVERRIDE.to_string());
    request.effort = Some(EFFORT_OVERRIDE.to_string());
    request.permission_mode = Some(PermissionMode::Default.as_wire_str().to_string());
    request.limits.strict_mcp_config = Some(true);
    request.limits.mcp_servers = Some(Vec::new());
    let run_id = harness.stack.manager.start(request).unwrap();
    let view = harness.finish(&run_id);
    assert_done(&view);
    for spec in harness.spy.specs.lock().unwrap().iter() {
        assert_eq!(spec.model.as_deref(), Some(MODEL_OVERRIDE));
        assert_eq!(spec.effort.as_deref(), Some(EFFORT_OVERRIDE));
        assert_eq!(spec.strict_mcp_config, Some(true));
        assert_eq!(spec.mcp_servers, Some(Vec::new()));
        assert_eq!(
            spec.permission_mode.policy(spec.headless),
            aidp_agents::PermissionPolicy::Default
        );
    }
}

/// A headless run asks `deny_unlisted` with the vault root added, through a restart and a retry.
#[test]
fn permissions_a_headless_run_never_prompts_through_a_restart_and_a_retry() {
    let draft_sessions = Arc::new(AtomicUsize::new(0));
    let counted = draft_sessions;
    let harness = plain_harness(HEADLESS_TEST, move |call| {
        let failing = call.label == DRAFT_STAGE
            && counted.fetch_add(1, Ordering::SeqCst) < FAILED_DRAFT_SESSIONS;
        if failing {
            Behaviour::raw(MALFORMED_REPLY)
        } else {
            Behaviour::ok()
        }
    });
    harness.provider.refuse(Refusal {
        shown: DEFAULT_MODE.to_string(),
        bypass_only: true,
    });
    let request = StartNativeRun {
        headless: true,
        ..harness.request(&fixture(GATED_TEMPLATE), &[ALL_GATES])
    };
    let run_id = harness.stack.manager.start(request).unwrap();
    let paused = harness.finish(&run_id);
    assert_eq!(paused.status, RunStatus::Paused, "{}", describe(&paused));

    let restarted = harness.restarted_stack();
    assert!(restarted.manager.get(&run_id).unwrap().request.headless);
    restarted.manager.retry(&run_id, DRAFT_STAGE).unwrap();
    let view = restarted.manager.wait_for(&run_id, SETTLE).unwrap();
    assert_done(&view);

    let run_dir = view.run_dir.to_string_lossy().to_string();
    let vault_root = aidp_core::vault::resolve_global().expect("the harness sets a vault");
    let vault_root = vault_root.root.to_string_lossy().to_string();
    let modes = asked_modes(&harness);
    assert_eq!(
        modes.len(),
        FAILED_DRAFT_SESSIONS + SESSIONS_FROM_THE_RETRY,
        "{modes:?}"
    );
    assert!(modes.iter().all(|mode| mode == DONT_ASK_MODE), "{modes:?}");
    for spec in harness.spy.specs.lock().unwrap().iter() {
        assert_eq!(
            spec.permission_mode.policy(spec.headless),
            aidp_agents::PermissionPolicy::Headless
        );
        assert_eq!(added_dirs(spec), vec![run_dir.clone(), vault_root.clone()]);
    }
    for session in view.session_ids() {
        assert!(restarted.sessions.get(&session).unwrap().headless);
    }
}

#[test]
fn vault_a_run_without_a_vault_keeps_its_directory_in_the_workspace() {
    let harness = dev_exemple_harness("native-no-vault");
    let request = StartNativeRun {
        no_vault: true,
        ..harness.request(&dev_exemple_template(), &[])
    };
    let run_id = harness
        .stack
        .manager
        .start(request)
        .expect("the run starts");
    let view = harness.finish(&run_id);

    assert_done(&view);
    assert!(
        view.run_dir
            .starts_with(harness.workspace.join(LEGACY_PIPELINES_DIR)),
        "{}",
        view.run_dir.display()
    );
}

#[test]
fn vault_a_requested_vault_wins_over_the_daemon_vault() {
    let harness = dev_exemple_harness("native-own-vault");
    let own = TempWorkspace::new("native-own-vault-root");
    let own_vault = own.child("vault");
    std::fs::create_dir_all(&own_vault).unwrap();
    let request = StartNativeRun {
        vault: Some(own_vault.clone()),
        ..harness.request(&dev_exemple_template(), &[])
    };
    let run_id = harness
        .stack
        .manager
        .start(request)
        .expect("the run starts");
    let view = harness.finish(&run_id);

    assert_done(&view);
    assert!(
        view.run_dir.starts_with(&own_vault),
        "{}",
        view.run_dir.display()
    );
}

#[test]
fn vault_a_run_without_a_choice_uses_the_daemon_vault() {
    let harness = dev_exemple_harness("native-daemon-vault");
    let run_id = run_dev_exemple(&harness);
    let daemon_vault = aidp_core::vault::resolve_global().expect("the harness sets a vault");

    assert!(harness
        .view(&run_id)
        .run_dir
        .starts_with(daemon_vault.pipelines_dir()));
}

fn step_outputs_template() -> PathBuf {
    fixture("step_outputs.yaml")
}

fn merged_outputs(view: &NativeRunView) -> BTreeMap<String, Value> {
    let mut outputs = BTreeMap::new();
    aidp_gateway_flows::flows::step_outputs::merge_stage_outputs(&mut outputs, view);
    outputs
}

#[test]
fn step_outputs_expose_the_result_json_of_the_last_stage() {
    let harness = plain_harness("native-step-outputs", |call| {
        if call.label == "review" {
            std::fs::create_dir_all(&call.stage_dir).unwrap();
            std::fs::write(
                call.stage_dir.join("result.json"),
                r#"{"verdict":"done","passed":false,"pr":42,"branch":"feat/x","findings":[{"id":1}],"meta":{"k":"v"}}"#,
            )
            .unwrap();
        }
        Behaviour::ok()
    });
    let run_id = harness.start(&step_outputs_template(), &[]);
    let view = harness.finish(&run_id);
    assert_done(&view);
    let outputs = merged_outputs(&view);
    assert_eq!(outputs["verdict"], serde_json::json!("done"));
    assert_eq!(outputs["passed"], serde_json::json!(false));
    assert_eq!(outputs["pr"], serde_json::json!(42));
    assert_eq!(outputs["findings"], serde_json::json!([{"id": 1}]));
    assert_eq!(outputs["meta"], serde_json::json!({"k": "v"}));
}

#[test]
fn step_outputs_fall_back_to_the_signals_of_the_last_stage() {
    let harness = plain_harness("native-step-outputs-signals", |call| {
        if call.label == "review" {
            Behaviour::ok()
                .signal("verdict", serde_json::json!("need-fix"))
                .signal("passed", serde_json::json!(true))
        } else {
            Behaviour::ok()
        }
    });
    let run_id = harness.start(&step_outputs_template(), &[]);
    let view = harness.finish(&run_id);
    assert_done(&view);
    let outputs = merged_outputs(&view);
    assert_eq!(outputs["verdict"], serde_json::json!("need-fix"));
    assert_eq!(outputs["passed"], serde_json::json!(true));
}

const RUN_EVENT_PREFIX: &str = "run.";
const EVENT_TYPE_KEY: &str = "type";
const EVENT_DATA_KEY: &str = "data";
const EVENT_RUN_ID_KEY: &str = "runId";
const EVENT_STATUS_KEY: &str = "status";
const EVENT_STAGE_KEY: &str = "stage";
const EVENT_STAGE_STATUS_KEY: &str = "stageStatus";
const NO_VALUE: &str = "-";
const LIFECYCLE_TAG: &str = "native-lifecycle";
const REASON_PARTS: usize = 2;
const SECOND_LAUNCH: usize = 2;
const FIRST_LAUNCH: usize = 1;
const FAILED_REPLY: &str =
    r#"{"status":"failed","summary":"left could not finish","outputs":{},"signals":{}}"#;
const PARALLEL_TEMPLATE: &str = "parallel_pair.yaml";
const LEFT_STAGE: &str = "left";
const RIGHT_STAGE: &str = "right";
const CLOSE_STAGE: &str = "close";
const SIBLING_HOLD: Duration = Duration::from_secs(3);
const STILL_EXECUTING: &str = "still executing";
const SIBLING_FAILED: &str = "left: failed beside a stage at its gate";
const CANCEL_RACES: usize = 15;
const STAGE_JOURNAL_KIND: i64 = 3;
const STAGE_RESET_EVENT: i64 = 7;
const PENDING_CODE: i64 = 1;
const LOOP_BODY_ROWS: usize = 2;

fn event_field(data: &Value, key: &str) -> String {
    data[key].as_str().unwrap_or(NO_VALUE).to_string()
}

fn lifecycle_snapshot(harness: &Harness, view: &NativeRunView) -> Vec<String> {
    let rows: Vec<String> = view
        .stages
        .iter()
        .map(|row| format!("{}={}", row.name, row.status.as_str()))
        .collect();
    let reason: Vec<&str> = view
        .reason
        .as_deref()
        .map(|text| {
            text.splitn(REASON_PARTS + 1, ':')
                .take(REASON_PARTS)
                .collect()
        })
        .unwrap_or_default();
    let mut lines = vec![
        format!(
            "run={} reason={}",
            view.status.as_str(),
            if reason.is_empty() {
                NO_VALUE.to_string()
            } else {
                reason.join(":")
            }
        ),
        format!("rows={}", rows.join(",")),
    ];
    for event in harness.bus.recent(500, 0) {
        let kind = event[EVENT_TYPE_KEY].as_str().unwrap_or_default();
        let data = &event[EVENT_DATA_KEY];
        if kind.starts_with(RUN_EVENT_PREFIX) && data[EVENT_RUN_ID_KEY] == view.run_id.as_str() {
            lines.push(format!(
                "{kind} {} {} {}",
                event_field(data, EVENT_STATUS_KEY),
                event_field(data, EVENT_STAGE_KEY),
                event_field(data, EVENT_STAGE_STATUS_KEY)
            ));
        }
    }
    lines
}

fn failing_draft(call: &Call) -> Behaviour {
    if call.label == DRAFT_STAGE && call.nth <= SECOND_LAUNCH {
        Behaviour::raw(MALFORMED_REPLY)
    } else {
        Behaviour::ok()
    }
}

fn paused_on_draft() -> (Harness, String) {
    let harness = plain_harness(LIFECYCLE_TAG, failing_draft);
    let run_id = harness.start(&fixture(GATED_TEMPLATE), &[ALL_GATES]);
    assert_eq!(harness.finish(&run_id).status, RunStatus::Paused);
    (harness, run_id)
}

const PAUSED_ON_DRAFT: [&str; 6] = [
    "run=paused reason=draft: reply rejected after one repair",
    "rows=draft=failed,ship=pending,finish=pending",
    "run.started running - -",
    "run.stage_changed running draft running",
    "run.stage_changed running draft failed",
    "run.stage_changed paused - -",
];

const RESUMED_AFTER_DRAFT: [&str; 14] = [
    "run=done reason=-",
    "rows=draft=done,ship=done,finish=done",
    "run.started running - -",
    "run.stage_changed running draft running",
    "run.stage_changed running draft failed",
    "run.stage_changed paused - -",
    "run.started running - -",
    "run.stage_changed running draft running",
    "run.stage_changed running draft done",
    "run.stage_changed running ship running",
    "run.stage_changed running ship done",
    "run.stage_changed running finish running",
    "run.stage_changed running finish done",
    "run.ended done - -",
];

#[test]
fn lifecycle_happy_path_snapshot() {
    let harness = plain_harness(LIFECYCLE_TAG, |_| Behaviour::ok());
    let run_id = harness.start(&fixture(GATED_TEMPLATE), &[ALL_GATES]);
    assert_done(&harness.finish(&run_id));
    assert_eq!(
        lifecycle_snapshot(&harness, &harness.view(&run_id)),
        [
            "run=done reason=-",
            "rows=draft=done,ship=done,finish=done",
            "run.started running - -",
            "run.stage_changed running draft running",
            "run.stage_changed running draft done",
            "run.stage_changed running ship running",
            "run.stage_changed running ship done",
            "run.stage_changed running finish running",
            "run.stage_changed running finish done",
            "run.ended done - -",
        ]
    );
}

#[test]
fn lifecycle_failing_stage_snapshot() {
    let (harness, run_id) = paused_on_draft();
    assert_eq!(
        lifecycle_snapshot(&harness, &harness.view(&run_id)),
        PAUSED_ON_DRAFT
    );
}

#[test]
fn lifecycle_gate_wait_and_approve_snapshot() {
    let harness = plain_harness(LIFECYCLE_TAG, |_| Behaviour::ok());
    let run_id = harness.start(&fixture(GATED_TEMPLATE), &[]);
    harness.wait_for_status(&run_id, RunStatus::WaitingGate);
    harness.stack.manager.approve(&run_id, GATE_STAGE).unwrap();
    assert_done(&harness.finish(&run_id));
    assert_eq!(
        lifecycle_snapshot(&harness, &harness.view(&run_id)),
        [
            "run=done reason=-",
            "rows=draft=done,ship=done,finish=done",
            "run.started running - -",
            "run.stage_changed running draft running",
            "run.stage_changed running draft done",
            "run.waiting_gate waiting_gate ship pending",
            "run.stage_changed running ship running",
            "run.stage_changed running ship done",
            "run.stage_changed running finish running",
            "run.stage_changed running finish done",
            "run.ended done - -",
        ]
    );
}

#[test]
fn lifecycle_retry_of_the_paused_stage_snapshot() {
    let (harness, run_id) = paused_on_draft();
    harness.stack.manager.retry(&run_id, DRAFT_STAGE).unwrap();
    assert_done(&harness.finish(&run_id));
    assert_eq!(
        lifecycle_snapshot(&harness, &harness.view(&run_id)),
        RESUMED_AFTER_DRAFT
    );
}

#[test]
fn lifecycle_retry_failed_and_retry_from_snapshot() {
    let (harness, run_id) = paused_on_draft();
    harness.stack.manager.retry_failed(&run_id).unwrap();
    assert_done(&harness.finish(&run_id));
    assert_eq!(
        lifecycle_snapshot(&harness, &harness.view(&run_id)),
        RESUMED_AFTER_DRAFT
    );
    let (other, other_id) = paused_on_draft();
    other
        .stack
        .manager
        .retry_from(&other_id, DRAFT_STAGE)
        .unwrap();
    assert_done(&other.finish(&other_id));
    assert_eq!(
        lifecycle_snapshot(&other, &other.view(&other_id)),
        RESUMED_AFTER_DRAFT
    );
}

#[test]
fn lifecycle_skip_of_the_paused_stage_snapshot() {
    let (harness, run_id) = paused_on_draft();
    harness.stack.manager.skip(&run_id, DRAFT_STAGE).unwrap();
    assert_done(&harness.finish(&run_id));
    assert_eq!(
        lifecycle_snapshot(&harness, &harness.view(&run_id)),
        [
            "run=done reason=-",
            "rows=draft=skipped,ship=done,finish=done",
            "run.started running - -",
            "run.stage_changed running draft running",
            "run.stage_changed running draft failed",
            "run.stage_changed paused - -",
            "run.started running - -",
            "run.stage_changed running ship running",
            "run.stage_changed running ship done",
            "run.stage_changed running finish running",
            "run.stage_changed running finish done",
            "run.ended done - -",
        ]
    );
}

#[test]
fn lifecycle_cancel_while_waiting_on_a_gate_snapshot() {
    let harness = plain_harness(LIFECYCLE_TAG, |_| Behaviour::ok());
    let run_id = harness.start(&fixture(GATED_TEMPLATE), &[]);
    harness.wait_for_status(&run_id, RunStatus::WaitingGate);
    harness.stack.manager.cancel(&run_id).unwrap();
    assert_eq!(harness.finish(&run_id).status, RunStatus::Cancelled);
    assert!(harness.stack.manager.retry_failed(&run_id).is_err());
    assert!(harness.stack.manager.cancel(&run_id).is_err());
    assert_eq!(
        lifecycle_snapshot(&harness, &harness.view(&run_id)),
        [
            "run=cancelled reason=run cancelled",
            "rows=draft=done,ship=pending,finish=pending",
            "run.started running - -",
            "run.stage_changed running draft running",
            "run.stage_changed running draft done",
            "run.waiting_gate waiting_gate ship pending",
            "run.ended cancelled - -",
        ]
    );
}

#[test]
fn lifecycle_cancel_while_running_snapshot() {
    let harness = plain_harness(LIFECYCLE_TAG, |call| {
        if call.label == DRAFT_STAGE {
            Behaviour::hang()
        } else {
            Behaviour::ok()
        }
    });
    let run_id = harness.start(&fixture(GATED_TEMPLATE), &[ALL_GATES]);
    harness.wait_for_session(&run_id, DRAFT_STAGE);
    harness.stack.manager.cancel(&run_id).unwrap();
    harness.finish(&run_id);
    assert_eq!(
        lifecycle_snapshot(&harness, &harness.view(&run_id)),
        [
            "run=cancelled reason=run cancelled",
            "rows=draft=cancelled,ship=pending,finish=pending",
            "run.started running - -",
            "run.stage_changed running draft running",
            "run.ended cancelled - -",
        ]
    );
}

#[test]
fn lifecycle_cancel_while_paused_snapshot() {
    let (harness, run_id) = paused_on_draft();
    harness.stack.manager.cancel(&run_id).unwrap();
    assert_eq!(
        lifecycle_snapshot(&harness, &harness.view(&run_id)),
        [
            "run=cancelled reason=run cancelled",
            "rows=draft=failed,ship=pending,finish=pending",
            "run.started running - -",
            "run.stage_changed running draft running",
            "run.stage_changed running draft failed",
            "run.stage_changed paused - -",
            "run.ended cancelled - -",
        ]
    );
}

#[test]
fn lifecycle_restart_interrupts_a_running_stage_once_then_fails_it() {
    let harness = plain_harness(LIFECYCLE_TAG, |call| {
        if call.label == FINISH_STAGE && call.nth <= SECOND_LAUNCH {
            Behaviour::hang()
        } else {
            Behaviour::ok()
        }
    });
    let run_id = harness.start(&fixture(GATED_TEMPLATE), &[ALL_GATES]);
    harness.wait_for_session(&run_id, FINISH_STAGE);
    let first = harness.restarted_stack();
    assert_eq!(first.manager.resume_all(), 1);
    wait_until("the second launch", SETTLE, || {
        harness.provider.count(FINISH_STAGE) == SECOND_LAUNCH
    });
    let second = harness.restarted_stack();
    assert_eq!(second.manager.resume_all(), 1);
    let view = second.manager.wait_for(&run_id, SETTLE).unwrap();
    assert_eq!(
        lifecycle_snapshot(&harness, &view),
        [
            "run=paused reason=finish: interrupted twice",
            "rows=draft=done,ship=done,finish=failed",
            "run.started running - -",
            "run.stage_changed running draft running",
            "run.stage_changed running draft done",
            "run.stage_changed running ship running",
            "run.stage_changed running ship done",
            "run.stage_changed running finish running",
            "run.started running - -",
            "run.stage_changed running finish running",
            "run.started running - -",
            "run.stage_changed paused - -",
        ]
    );
}

#[test]
fn lifecycle_approve_of_a_cancelled_run_is_refused_and_changes_nothing() {
    let harness = plain_harness(LIFECYCLE_TAG, |_| Behaviour::ok());
    let run_id = harness.start(&fixture(GATED_TEMPLATE), &[]);
    harness.wait_for_status(&run_id, RunStatus::WaitingGate);
    harness.stack.manager.cancel(&run_id).unwrap();
    assert_eq!(harness.finish(&run_id).status, RunStatus::Cancelled);
    let refusal = harness
        .stack
        .manager
        .approve(&run_id, GATE_STAGE)
        .unwrap_err();
    assert!(
        refusal.to_string().contains("native_run_terminal"),
        "{refusal}"
    );
    let view = harness.stack.manager.wait_for(&run_id, SETTLE).unwrap();
    assert_eq!(harness.provider.count(GATE_STAGE), 0);
    assert_eq!(
        lifecycle_snapshot(&harness, &view),
        [
            "run=cancelled reason=run cancelled",
            "rows=draft=done,ship=pending,finish=pending",
            "run.started running - -",
            "run.stage_changed running draft running",
            "run.stage_changed running draft done",
            "run.waiting_gate waiting_gate ship pending",
            "run.ended cancelled - -",
        ]
    );
}

const SELECT_JOURNAL: &str =
    "SELECT kind, event, to_state FROM transitions WHERE kind IN (2, 3) ORDER BY kind, entity, seq";

fn run_journal(harness: &Harness, run_id: &str) -> Vec<(i64, i64, i64)> {
    let view = harness.view(run_id);
    let vault = aidp_core::vault::resolve_global().expect("the harness sets a vault");
    let database = aidp_core::run::database_for(Some(&vault.root), &view.workspace).unwrap();
    database
        .read(|connection| {
            let mut select = connection.prepare(SELECT_JOURNAL)?;
            let rows = select.query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        })
        .unwrap()
}

#[test]
fn lifecycle_journal_of_a_happy_run_and_of_a_paused_retry() {
    let harness = plain_harness(LIFECYCLE_TAG, |_| Behaviour::ok());
    let run_id = harness.start(&fixture(GATED_TEMPLATE), &[ALL_GATES]);
    assert_done(&harness.finish(&run_id));
    let stage_pair = [(3, 1, 2), (3, 2, 3)];
    let mut expected = vec![(2, 1, 2), (2, 6, 5)];
    for _ in 0..3 {
        expected.extend(stage_pair);
    }
    assert_eq!(run_journal(&harness, &run_id), expected);

    let (paused, paused_id) = paused_on_draft();
    paused.stack.manager.retry(&paused_id, DRAFT_STAGE).unwrap();
    assert_done(&paused.finish(&paused_id));
    assert_eq!(run_journal(&paused, &paused_id), retried_draft_journal());
}

fn retried_draft_journal() -> Vec<(i64, i64, i64)> {
    let stage_pair = [(3, 1, 2), (3, 2, 3)];
    let mut expected = vec![(2, 1, 2), (2, 5, 4), (2, 2, 2), (2, 6, 5)];
    expected.extend([(3, 1, 2), (3, 3, 4), (3, 7, 1), (3, 1, 2), (3, 2, 3)]);
    expected.extend(stage_pair);
    expected.extend(stage_pair);
    expected
}

#[test]
fn a_retry_from_a_stage_journals_only_the_rows_that_changed() {
    let (harness, run_id) = paused_on_draft();
    harness
        .stack
        .manager
        .retry_from(&run_id, DRAFT_STAGE)
        .unwrap();
    assert_done(&harness.finish(&run_id));
    assert_eq!(run_journal(&harness, &run_id), retried_draft_journal());
}

#[test]
fn a_loop_journals_one_reset_per_body_row_and_iteration() {
    let harness = plain_harness("native-journal-loop", loop_behaviour(true, false));
    let run_id = harness.start(&fixture(CONDITIONS_TEMPLATE), &[]);
    assert_eq!(harness.finish(&run_id).status, RunStatus::Paused);
    let resets = run_journal(&harness, &run_id)
        .into_iter()
        .filter(|&(kind, event, to_state)| {
            kind == STAGE_JOURNAL_KIND && event == STAGE_RESET_EVENT && to_state == PENDING_CODE
        })
        .count();
    assert_eq!(resets, LOOP_BODY_ROWS);
}

fn failing_left_holding_right(call: &Call) -> Behaviour {
    match call.label.as_str() {
        LEFT_STAGE if call.nth == FIRST_LAUNCH => Behaviour::raw(FAILED_REPLY),
        RIGHT_STAGE => Behaviour::ok().hold(SIBLING_HOLD),
        _ => Behaviour::ok(),
    }
}

#[test]
fn a_sibling_failing_beside_a_running_stage_pauses_the_run_without_failing_it() {
    let harness = plain_harness("native-parallel-busy", failing_left_holding_right);
    let run_id = harness.start(&fixture(PARALLEL_TEMPLATE), &[]);
    let paused = harness.wait_for_status(&run_id, RunStatus::Paused);
    assert_eq!(row_status(&paused, RIGHT_STAGE), NativeStageStatus::Running);
    let manager = &harness.stack.manager;
    for refusal in [
        manager.retry_from(&run_id, LEFT_STAGE),
        manager.retry(&run_id, LEFT_STAGE),
        manager.retry_failed(&run_id),
        manager.skip(&run_id, LEFT_STAGE),
    ] {
        let error = refusal.unwrap_err().to_string();
        assert!(error.contains(STILL_EXECUTING), "{error}");
    }
    let untouched = harness.view(&run_id);
    assert_eq!(untouched.status, RunStatus::Paused);
    assert_eq!(
        row_status(&untouched, LEFT_STAGE),
        NativeStageStatus::Failed
    );
    assert_eq!(
        row_status(&untouched, RIGHT_STAGE),
        NativeStageStatus::Running
    );

    let settled = harness.finish(&run_id);
    assert_eq!(settled.status, RunStatus::Paused, "{}", describe(&settled));
    assert_eq!(row_status(&settled, LEFT_STAGE), NativeStageStatus::Failed);
    assert_eq!(row_status(&settled, RIGHT_STAGE), NativeStageStatus::Done);

    manager.retry_failed(&run_id).unwrap();
    assert_done(&harness.finish(&run_id));
    assert_eq!(harness.provider.count(RIGHT_STAGE), 1);
    assert_eq!(harness.provider.count(CLOSE_STAGE), 1);
}

#[test]
fn cancelling_a_busy_paused_run_stops_the_sibling_and_ends_the_run() {
    let harness = plain_harness("native-parallel-cancel", |call| match call.label.as_str() {
        LEFT_STAGE if call.nth == FIRST_LAUNCH => Behaviour::raw(FAILED_REPLY),
        RIGHT_STAGE => Behaviour::hang(),
        _ => Behaviour::ok(),
    });
    let run_id = harness.start(&fixture(PARALLEL_TEMPLATE), &[]);
    harness.wait_for_status(&run_id, RunStatus::Paused);
    harness.stack.manager.cancel(&run_id).unwrap();
    let view = harness.finish(&run_id);
    assert_eq!(view.status, RunStatus::Cancelled, "{}", describe(&view));
    assert_eq!(row_status(&view, RIGHT_STAGE), NativeStageStatus::Cancelled);
    assert_eq!(row_status(&view, LEFT_STAGE), NativeStageStatus::Failed);
    assert!(harness.stack.manager.cancel(&run_id).is_err());
}

#[test]
fn a_cancel_racing_the_end_of_the_executor_always_answers_ok() {
    for _ in 0..CANCEL_RACES {
        let harness = plain_harness("native-cancel-race", |call| {
            if call.label == DRAFT_STAGE {
                Behaviour::hang()
            } else {
                Behaviour::ok()
            }
        });
        let run_id = harness.start(&fixture(GATED_TEMPLATE), &[ALL_GATES]);
        harness.wait_for_session(&run_id, DRAFT_STAGE);
        harness.stack.manager.cancel(&run_id).unwrap();
        let view = harness.finish(&run_id);
        assert_eq!(view.status, RunStatus::Cancelled, "{}", describe(&view));
        assert_eq!(row_status(&view, DRAFT_STAGE), NativeStageStatus::Cancelled);
    }
}

#[test]
fn a_paused_run_with_a_pending_gate_is_approved_after_a_restart() {
    let harness = plain_harness("native-paused-gate", |_| Behaviour::ok());
    let run_id = harness.start(&fixture(GATED_TEMPLATE), &[]);
    harness.wait_for_status(&run_id, RunStatus::WaitingGate);
    harness.stack.manager.shutdown();
    let view = harness.view(&run_id);
    let vault = aidp_core::vault::resolve_global().expect("the harness sets a vault");
    let database = aidp_core::run::database_for(Some(&vault.root), &view.workspace).unwrap();
    let store = RunStore::open(&database, &run_id).unwrap();
    store
        .transition(RunMachineEvent::Halted, Some(SIBLING_FAILED.to_string()))
        .unwrap();

    let restarted = harness.restarted_stack();
    assert_eq!(restarted.manager.resume_all(), 0);
    let paused = restarted.manager.get(&run_id).unwrap();
    assert_eq!(paused.status, RunStatus::Paused);
    assert_eq!(paused.pending_gate.as_deref(), Some(GATE_STAGE));
    restarted.manager.approve(&run_id, GATE_STAGE).unwrap();
    assert_done(&restarted.manager.wait_for(&run_id, SETTLE).unwrap());
    assert_eq!(harness.provider.count(DRAFT_STAGE), 1);
    assert_eq!(harness.provider.count(GATE_STAGE), 1);
    restarted.manager.shutdown();
}

#[test]
fn a_run_finished_by_this_daemon_is_reported_as_newly_settled() {
    let harness = dev_exemple_harness("native-settled-live");
    let run_id = run_dev_exemple(&harness);

    let found = harness.stack.manager.list_unsettled();

    assert!(found.open.is_empty());
    assert_eq!(found.newly_settled.len(), 1);
    assert_eq!(found.newly_settled[0].run_id, run_id);
}

/// Holds the first release until the test lets it go.
#[derive(Default)]
struct HeldLock {
    inner: LocalLock,
    releasing: AtomicBool,
    proceed: AtomicBool,
}

impl WorkspaceLock for HeldLock {
    fn try_acquire(&self, workspace_key: &str) -> bool {
        self.inner.try_acquire(workspace_key)
    }

    fn release(&self, workspace_key: &str) {
        if !self.releasing.swap(true, Ordering::SeqCst) {
            wait_until("the release to proceed", SETTLE, || {
                self.proceed.load(Ordering::SeqCst)
            });
        }
        self.inner.release(workspace_key);
    }

    fn is_busy(&self, workspace_key: &str) -> bool {
        self.inner.is_busy(workspace_key)
    }
}

#[test]
fn a_cancel_received_while_the_executor_leaves_a_paused_run_still_cancels_it() {
    let mut harness = plain_harness(LIFECYCLE_TAG, failing_draft);
    let lock = Arc::new(HeldLock::default());
    harness.stack = build_stack_with_lock(
        &harness.state_dir,
        &harness.bus,
        &harness.projects,
        &harness.spy,
        harness.git.clone(),
        lock.clone(),
    );
    let run_id = harness.start(&fixture(GATED_TEMPLATE), &[ALL_GATES]);
    wait_until("the executor to release the run", SETTLE, || {
        lock.releasing.load(Ordering::SeqCst)
    });
    assert_eq!(harness.view(&run_id).status, RunStatus::Paused);

    harness.stack.manager.cancel(&run_id).unwrap();
    lock.proceed.store(true, Ordering::SeqCst);

    assert_eq!(
        harness
            .wait_for_status(&run_id, RunStatus::Cancelled)
            .status,
        RunStatus::Cancelled
    );
}

fn stage_output_tokens(harness: &Harness, run_id: &str, stage: &str) -> u64 {
    let state = harness.state_json(run_id);
    state["stages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|found| found["name"] == stage)
        .and_then(|found| found["usage"]["output"].as_u64())
        .unwrap_or_else(|| panic!("no usage for {stage}"))
}

#[test]
fn autonomy_both_sessions_of_a_relaunched_stage_are_counted() {
    for (tag, decide) in [
        (
            "native-auto-usage-once",
            blocks_once as fn(&Call) -> Behaviour,
        ),
        ("native-auto-usage-twice", blocks_always),
    ] {
        let harness = plain_harness(tag, decide);
        let run_id = harness.start_autonomous(&autonomy_template());
        harness.finish(&run_id);
        assert_eq!(harness.provider.count(ASK_STAGE), 2, "{tag}");
        let relaunched = stage_output_tokens(&harness, &run_id, ASK_STAGE);

        let single = plain_harness(&format!("{tag}-single"), |_| Behaviour::ok());
        let single_id = single.start_autonomous(&autonomy_template());
        assert_done(&single.finish(&single_id));

        assert_eq!(
            relaunched,
            2 * stage_output_tokens(&single, &single_id, ASK_STAGE),
            "{tag}"
        );
    }
}

#[test]
fn autonomy_answers_a_blocked_plan_task_like_a_plain_stage() {
    const BLOCKED_TASK: &str = "implementation#T1";
    let harness = Harness::new(
        "native-auto-task",
        ScriptedProvider::new(Some(PLAN_JSON), |call| {
            if call.label == BLOCKED_TASK && call.nth == 1 {
                Behaviour::raw(BLOCKED_REPLY)
            } else {
                dev_exemple_behaviour(call)
            }
        }),
    );
    let run_id = harness.start_autonomous(&dev_exemple_template());
    let view = harness.finish(&run_id);

    assert_done(&view);
    assert_eq!(harness.provider.count(BLOCKED_TASK), 2);
}
