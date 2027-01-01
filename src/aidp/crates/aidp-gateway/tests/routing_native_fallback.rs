//! A stage routed by `auto` whose session ends on a quota error is relaunched once on the next
//! provider of its chain; the exhausted provider stays out of the next launches, and nothing else
//! (a pinned stage, another failure, a cancelled run) relaunches.

use crate::native_runs::fake_provider;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use aidp_agents::{
    models::{agent_handle::AgentHandle, agent_spec::AgentSpec, enums::agent_error::AgentError},
    AgentEvent, AgentProvider, Capabilities, ProvidersConfig, RateWindowSignal,
};
use aidp_core::models::enums::run_status::RunStatus;
use aidp_core::process_runner::ProcessRunner;
use aidp_gateway_base::bus::Bus;
use aidp_gateway_base::models::budget_guard::AlwaysAllow;
use aidp_gateway_base::models::enums::native_stage_status::NativeStageStatus;
use aidp_gateway_base::models::local_lock::LocalLock;
use aidp_gateway_base::models::native_run_start::StartNativeRun;
use aidp_gateway_base::models::native_run_view::NativeRunView;
use aidp_gateway_runs::native_runs::{NativeDeps, NativeRunManager};
use aidp_gateway_sessions::projects::Projects;
use aidp_gateway_sessions::routing::{cooldowns_file, decisions_file, load_cooldowns};
use aidp_gateway_sessions::sessions::SessionManager;
use aidp_testkit::models::fake_script::FakeScript;
use aidp_testkit::wait::holds_within;
use aidp_testkit::{env_guard::EnvGuard, fake_git::FakeGit, temp_workspace::TempWorkspace};
use fake_provider::{Behaviour, ScriptedProvider};
use serde_json::Value;

const CONFIG: &str = include_str!("fixtures/routing/native_config.json");
const AUTO_TEMPLATE: &str = "fixtures/routing/auto_stage.yaml";
const PINNED_TEMPLATE: &str = "fixtures/routing/pinned_stage.yaml";
const PARALLEL_TEMPLATE: &str = "fixtures/routing/parallel_auto.yaml";
const QUOTA_TEXT: &str = "429 Too Many Requests: quota exhausted";
const ORDINARY_TEXT: &str = "compile failed in Player.cs";
const ERROR_SUBTYPE: &str = "error_during_execution";
const INVALID_REPLY: &str = "this is not json";
const MONTHLY_WINDOW: &str = "monthly";
const STAGE_MARKER: &str = "AIDP_STAGE=";
const EXHAUSTED: &str = "alpha";
const FALLBACK: &str = "beta";
const STAGE: &str = "draft";
const LEFT_STAGE: &str = "left";
const RIGHT_STAGE: &str = "right";
const AIDP_DIR: &str = ".aidp";
const CONFIG_FILE: &str = "config.json";
const FEATURE_INPUT: &str = "feature";
const VAULT_ENV: &str = "AIDP_VAULT";
const HOME_ENV: &str = "HOME";
const USER_PROFILE_ENV: &str = "USERPROFILE";
const SESSION_ENDED_EVENT: &str = "session.ended";
const EVENT_TYPE_KEY: &str = "type";
const README: &str = "README.md";
const SETTLE: Duration = Duration::from_secs(45);
const POLL: Duration = Duration::from_millis(10);
const SLOW_POLL: Duration = Duration::from_millis(400);
const OVERLAP: Duration = Duration::from_millis(300);
const MINUTE_MS: i64 = 60_000;

/// A provider whose every session ends on a failed turn carrying `text`, after `delay`.
struct FailingProvider {
    id: &'static str,
    text: &'static str,
    delay: Duration,
    launches: AtomicUsize,
}

impl FailingProvider {
    fn new(id: &'static str, text: &'static str, delay: Duration) -> Arc<Self> {
        Arc::new(Self {
            id,
            text,
            delay,
            launches: AtomicUsize::new(0),
        })
    }

    fn launched(&self) -> usize {
        self.launches.load(Ordering::SeqCst)
    }
}

impl AgentProvider for FailingProvider {
    fn id(&self) -> &str {
        self.id
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities::default()
    }

    fn start(&self, spec: AgentSpec) -> Result<AgentHandle, AgentError> {
        self.launches.fetch_add(1, Ordering::SeqCst);
        let script = FakeScript::new()
            .delay(self.delay)
            .emit(AgentEvent::TurnEnded {
                is_error: true,
                subtype: Some(ERROR_SUBTYPE.to_string()),
                result: self.text.to_string(),
                cost_usd: None,
                usage: None,
                duration_ms: None,
            })
            .exit_code(1);
        aidp_testkit::FakeProvider::new(script).start(spec)
    }
}

struct Setup {
    manager: Arc<NativeRunManager>,
    sessions: Arc<SessionManager>,
    bus: Arc<Bus>,
    exhausted: Arc<FailingProvider>,
    fallback: Arc<ScriptedProvider>,
    project_id: String,
    state_dir: PathBuf,
    _root: TempWorkspace,
    _env: EnvGuard,
}

fn setup(
    tag: &str,
    exhausted: Arc<FailingProvider>,
    fallback: Arc<ScriptedProvider>,
    poll: Duration,
) -> Setup {
    let root = TempWorkspace::new(tag);
    let home = root.child("home");
    let vault = root.child("vault");
    let workspace = root.child("workspace");
    let state_dir = root.state_dir().to_path_buf();
    for directory in [&home, &vault, &state_dir] {
        std::fs::create_dir_all(directory).unwrap();
    }
    std::fs::create_dir_all(&workspace).unwrap();
    let git = Arc::new(FakeGit::new());
    git.seed(&workspace, None, "main", &[(README, "original\n")]);
    std::fs::create_dir_all(home.join(AIDP_DIR)).unwrap();
    std::fs::write(home.join(AIDP_DIR).join(CONFIG_FILE), CONFIG).unwrap();
    let env = EnvGuard::with(&[
        (VAULT_ENV, Some(vault.to_str().unwrap())),
        (HOME_ENV, Some(home.to_str().unwrap())),
        (USER_PROFILE_ENV, Some(home.to_str().unwrap())),
    ]);
    let projects = Arc::new(Projects::load(&state_dir));
    let project_id = projects.add(workspace.to_str().unwrap()).id;
    let bus = Arc::new(Bus::new());
    let runner: Arc<dyn ProcessRunner> = git;
    let config: Value = serde_json::from_str(CONFIG).unwrap();
    let sessions =
        SessionManager::load_with_runner(&state_dir, bus.clone(), projects.clone(), runner)
            .with_provider(EXHAUSTED, exhausted.clone())
            .with_provider(FALLBACK, fallback.clone())
            .with_providers_config(ProvidersConfig::from_config_json(&config).unwrap());
    let mut deps = NativeDeps::new(
        sessions.clone(),
        projects,
        bus.clone(),
        Arc::new(AlwaysAllow),
        Arc::new(LocalLock::default()),
        &state_dir,
        None,
    );
    deps.poll_interval = poll;
    Setup {
        manager: NativeRunManager::new(deps),
        sessions,
        bus,
        exhausted,
        fallback,
        project_id,
        state_dir,
        _root: root,
        _env: env,
    }
}

fn standard(tag: &str) -> Setup {
    setup(
        tag,
        FailingProvider::new(EXHAUSTED, QUOTA_TEXT, Duration::ZERO),
        ScriptedProvider::named(FALLBACK, None, |_| Behaviour::ok()),
        POLL,
    )
}

fn start_request(setup: &Setup, template: &str) -> StartNativeRun {
    StartNativeRun {
        project_id: setup.project_id.clone(),
        template_id: Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join(template)
            .to_string_lossy()
            .to_string(),
        inputs: [(FEATURE_INPUT.to_string(), Value::from("routing"))].into(),
        ..StartNativeRun::default()
    }
}

fn run(setup: &Setup, template: &str) -> NativeRunView {
    let run_id = setup.manager.start(start_request(setup, template)).unwrap();
    setup.manager.wait_for(&run_id, SETTLE).unwrap()
}

fn log_lines(state_dir: &Path, count: usize) -> Vec<Value> {
    let mut lines: Vec<Value> = Vec::new();
    holds_within(SETTLE, || {
        lines = std::fs::read_to_string(decisions_file(state_dir))
            .unwrap_or_default()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        lines.len() >= count
    });
    lines
}

fn describe(view: &NativeRunView) -> String {
    format!("{:?} {:?} {:?}", view.status, view.reason, view.stages)
}

/// Port of `a_stage_that_ends_on_a_quota_error_relaunches_once_on_the_next_provider`.
#[test]
fn a_stage_that_ends_on_a_quota_error_relaunches_once_on_the_next_provider() {
    let setup = standard("routing_native_fallback");
    let run_id = setup
        .manager
        .start(start_request(&setup, AUTO_TEMPLATE))
        .unwrap();
    let view = setup.manager.wait_for(&run_id, SETTLE).unwrap();
    assert_eq!(view.status, RunStatus::Done, "{}", describe(&view));
    assert_eq!(setup.exhausted.launched(), 1);
    assert_eq!(setup.fallback.count(STAGE), 1);
    assert_eq!(view.stage(STAGE).unwrap().attempts, 2);

    let now = aidp_gateway_base::time::now_ms();
    let cooldowns = load_cooldowns(&setup.state_dir, now);
    assert!(cooldowns[EXHAUSTED] > now + 20 * MINUTE_MS);

    let lines = log_lines(&setup.state_dir, 4);
    let summary: Vec<(String, String)> = lines
        .iter()
        .map(|line| {
            let provider = line.get("chosen").or_else(|| line.get("provider"));
            (
                line["event"].as_str().unwrap().to_string(),
                provider.unwrap().as_str().unwrap().to_string(),
            )
        })
        .collect();
    assert_eq!(
        summary,
        [
            ("decision".to_string(), EXHAUSTED.to_string()),
            ("outcome".to_string(), EXHAUSTED.to_string()),
            ("decision".to_string(), FALLBACK.to_string()),
            ("outcome".to_string(), FALLBACK.to_string()),
        ]
    );
    assert_eq!(lines[0]["rule"], "analysis");
    assert_eq!(lines[0]["kind"], "stage");
    assert_eq!(lines[0]["stage"], STAGE);
    assert_eq!(lines[0]["runId"], run_id.as_str());
    assert_eq!(lines[1]["quotaError"], true);
    assert_eq!(lines[2]["skipped"][0]["provider"], EXHAUSTED);
    assert_eq!(lines[3]["outcome"], "done");
}

/// Port of `the_exhausted_provider_stays_out_of_the_next_run`.
#[test]
fn the_exhausted_provider_stays_out_of_the_next_run() {
    let setup = standard("routing_native_next_run");
    run(&setup, AUTO_TEMPLATE);
    let before = setup.exhausted.launched();
    let view = run(&setup, AUTO_TEMPLATE);
    assert_eq!(view.status, RunStatus::Done, "{}", describe(&view));
    assert_eq!(setup.exhausted.launched(), before);
}

/// New: when every provider of the chain is out of quota the stage fails as before, once, with
/// the failure of the second provider and a note that it was relaunched.
#[test]
fn a_stage_whose_every_provider_is_out_of_quota_fails_after_one_relaunch() {
    let setup = setup(
        "routing_native_all_exhausted",
        FailingProvider::new(EXHAUSTED, QUOTA_TEXT, Duration::ZERO),
        ScriptedProvider::named(FALLBACK, None, |_| Behaviour::ok()),
        POLL,
    );
    let second = FailingProvider::new(FALLBACK, QUOTA_TEXT, Duration::ZERO);
    setup
        .sessions
        .clone()
        .with_provider(FALLBACK, second.clone());
    let view = run(&setup, AUTO_TEMPLATE);
    assert_ne!(view.status, RunStatus::Done, "{}", describe(&view));
    let row = view.stage(STAGE).unwrap();
    assert_eq!(row.status, NativeStageStatus::Failed);
    let reason = row.reason.as_deref().unwrap();
    assert!(reason.contains("quota exhausted"), "{reason}");
    assert!(reason.contains("relaunched once"), "{reason}");
    assert_eq!((setup.exhausted.launched(), second.launched()), (1, 1));
    assert_eq!(row.attempts, 2);
}

/// New: a stage pinned to a concrete provider is never relaunched, but the cooldown starts.
#[test]
fn a_pinned_stage_is_not_relaunched_on_a_quota_error() {
    let setup = standard("routing_native_pinned");
    let view = run(&setup, PINNED_TEMPLATE);
    assert_ne!(view.status, RunStatus::Done, "{}", describe(&view));
    assert_eq!(setup.exhausted.launched(), 1);
    assert_eq!(setup.fallback.count(STAGE), 0);
    assert_eq!(view.stage(STAGE).unwrap().attempts, 1);
    assert!(!view
        .stage(STAGE)
        .unwrap()
        .reason
        .as_deref()
        .unwrap()
        .contains("relaunched"));
    assert!(
        load_cooldowns(&setup.state_dir, aidp_gateway_base::time::now_ms()).contains_key(EXHAUSTED)
    );
}

/// New: an `auto` stage that fails for another reason is not relaunched and starts no cooldown.
#[test]
fn an_auto_stage_that_fails_on_another_error_is_not_relaunched() {
    let setup = setup(
        "routing_native_other_failure",
        FailingProvider::new(EXHAUSTED, ORDINARY_TEXT, Duration::ZERO),
        ScriptedProvider::named(FALLBACK, None, |_| Behaviour::ok()),
        POLL,
    );
    let view = run(&setup, AUTO_TEMPLATE);
    assert_eq!(view.stage(STAGE).unwrap().status, NativeStageStatus::Failed);
    assert_eq!(setup.exhausted.launched(), 1);
    assert_eq!(setup.fallback.count(STAGE), 0);
    assert!(!cooldowns_file(&setup.state_dir).exists());
    let lines = log_lines(&setup.state_dir, 2);
    assert_eq!(lines[1]["quotaError"], false);
}

/// New: a run cancelled after the first provider ran out of quota and before the relaunch ends
/// cancelled and never reaches the second provider.
#[test]
fn a_cancel_between_the_attempts_stops_the_relaunch() {
    let setup = setup(
        "routing_native_cancel",
        FailingProvider::new(EXHAUSTED, QUOTA_TEXT, OVERLAP),
        ScriptedProvider::named(FALLBACK, None, |_| Behaviour::ok()),
        SLOW_POLL,
    );
    let run_id = setup
        .manager
        .start(start_request(&setup, AUTO_TEMPLATE))
        .unwrap();
    let events = setup.bus.subscribe();
    let manager = setup.manager.clone();
    let target = run_id.clone();
    let canceller = std::thread::spawn(move || {
        let deadline = Instant::now() + SETTLE;
        while Instant::now() < deadline {
            let Ok(event) = events.recv_timeout(POLL) else {
                continue;
            };
            if event[EVENT_TYPE_KEY] == SESSION_ENDED_EVENT {
                manager.cancel(&target).unwrap();
                return;
            }
        }
    });
    let view = setup.manager.wait_for(&run_id, SETTLE).unwrap();
    canceller.join().unwrap();
    assert_eq!(view.status, RunStatus::Cancelled, "{}", describe(&view));
    assert_eq!(setup.exhausted.launched(), 1);
    assert_eq!(setup.fallback.count(STAGE), 0);
}

/// New: two sibling `auto` stages that both ran out of quota on the first provider each fall back
/// once, and the exhausted provider is launched once for each.
#[test]
fn parallel_sibling_stages_each_fall_back_once() {
    let setup = setup(
        "routing_native_parallel",
        FailingProvider::new(EXHAUSTED, QUOTA_TEXT, OVERLAP),
        ScriptedProvider::named(FALLBACK, None, |_| Behaviour::ok()),
        POLL,
    );
    let view = run(&setup, PARALLEL_TEMPLATE);
    assert_eq!(view.status, RunStatus::Done, "{}", describe(&view));
    assert_eq!(setup.exhausted.launched(), 2);
    assert_eq!(setup.fallback.count(LEFT_STAGE), 1);
    assert_eq!(setup.fallback.count(RIGHT_STAGE), 1);
    for name in [LEFT_STAGE, RIGHT_STAGE] {
        assert_eq!(view.stage(name).unwrap().attempts, 2, "{name}");
    }
}

/// New: the repair of an autonomous stage that left its pinned provider resumes on the one it ran on.
#[test]
fn the_repair_of_a_stage_that_fell_back_resumes_its_session() {
    let setup = setup(
        "routing_native_repair",
        FailingProvider::new(EXHAUSTED, QUOTA_TEXT, Duration::ZERO),
        ScriptedProvider::named(FALLBACK, None, |call| {
            if call.nth == 1 {
                Behaviour::raw(INVALID_REPLY)
            } else {
                Behaviour::ok()
            }
        }),
        POLL,
    );
    setup.sessions.note_provider_monthly_cap(
        EXHAUSTED,
        Some(RateWindowSignal {
            name: MONTHLY_WINDOW.to_string(),
            utilization: 1.0,
            resets_at_ms: aidp_gateway_base::time::now_ms() + MINUTE_MS,
        }),
    );
    let request = StartNativeRun {
        autonomous: true,
        ..start_request(&setup, PINNED_TEMPLATE)
    };
    let run_id = setup.manager.start(request).unwrap();
    let view = setup.manager.wait_for(&run_id, SETTLE).unwrap();

    assert_eq!(view.status, RunStatus::Done, "{}", describe(&view));
    assert_eq!(setup.exhausted.launched(), 0);
    let calls = setup.fallback.calls();
    assert_eq!(calls.len(), 2);
    assert!(calls[0].prompt.contains(STAGE_MARKER));
    assert!(!calls[1].prompt.contains(STAGE_MARKER));
}
