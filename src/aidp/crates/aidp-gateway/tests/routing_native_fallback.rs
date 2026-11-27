//! A stage routed by `auto` whose session ends on a quota error is relaunched once on the next
//! provider of its chain, and the exhausted provider stays out of the next launches.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use aidp_agents::{
    AgentError, AgentEvent, AgentHandle, AgentProvider, AgentSpec, Capabilities, ProvidersConfig,
};
use aidp_core::process_runner::{ProcessRunner, ScriptedProcessRunner};
use aidp_gateway::bus::Bus;
use aidp_gateway::flows::registry::AlwaysAllow;
use aidp_gateway::models::enums::native_run_status::NativeRunStatus;
use aidp_gateway::models::native_run_start::StartNativeRun;
use aidp_gateway::models::LocalLock;
use aidp_gateway::native_runs::{NativeDeps, NativeRunManager};
use aidp_gateway::projects::Projects;
use aidp_gateway::routing::{decisions_file, load_cooldowns};
use aidp_gateway::sessions::SessionManager;
use aidp_testkit::fake_provider::FakeProvider;
use aidp_testkit::fake_provider_script::FakeScript;
use aidp_testkit::{EnvGuard, GitFixture, TempWorkspace};
use serde_json::Value;

use crate::native_runs::fake_provider::{Behaviour, ScriptedProvider};

const CONFIG: &str = include_str!("fixtures/routing/native_config.json");
const TEMPLATE: &str = "fixtures/routing/auto_stage.yaml";
const INIT_LINE: &str =
    r#"{"type":"system","subtype":"init","session_id":"quota-session","model":"m"}"#;
const QUOTA_LINE: &str = r#"{"type":"result","subtype":"error_during_execution","is_error":true,"result":"Claude AI usage limit reached|1700000000","duration_ms":1,"usage":{"input_tokens":1,"output_tokens":1}}"#;
const EXHAUSTED: &str = "alpha";
const FALLBACK: &str = "beta";
const STAGE: &str = "draft";
const FEATURE_INPUT: &str = "feature";
const VAULT_ENV: &str = "AIDP_VAULT";
const HOME_ENV: &str = "HOME";
const USER_PROFILE_ENV: &str = "USERPROFILE";
const README: &str = "README.md";
const SETTLE: Duration = Duration::from_secs(45);
const POLL: Duration = Duration::from_millis(10);
const MINUTE_MS: i64 = 60_000;
const WORKSPACE_FIXTURE: GitFixture<'static> = GitFixture {
    files: &[(README, "original\n")],
    empty_directories: &[],
    branch: None,
    user_name: "routing",
    user_email: "routing@example.test",
    autocrlf_off: true,
};

/// A provider whose every session ends on a Claude usage-limit error.
struct ExhaustedProvider {
    launches: AtomicUsize,
}

impl AgentProvider for ExhaustedProvider {
    fn id(&self) -> &str {
        EXHAUSTED
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities::default()
    }

    fn start(&self, spec: AgentSpec) -> Result<AgentHandle, AgentError> {
        self.launches.fetch_add(1, Ordering::SeqCst);
        let script = [INIT_LINE, QUOTA_LINE]
            .into_iter()
            .fold(FakeScript::new(), |script, line| {
                let message: Value = serde_json::from_str(line).unwrap();
                script.emit(AgentEvent::Raw(message))
            })
            .exit_code(1);
        FakeProvider::new(script).start(spec)
    }
}

struct Setup {
    manager: Arc<NativeRunManager>,
    exhausted: Arc<ExhaustedProvider>,
    fallback: Arc<ScriptedProvider>,
    project_id: String,
    state_dir: PathBuf,
    _root: TempWorkspace,
    _env: EnvGuard,
}

fn setup(tag: &str) -> Setup {
    let root = TempWorkspace::new(tag);
    let home = root.child("home");
    let vault = root.child("vault");
    let workspace = root.child("workspace");
    let state_dir = root.state_dir().to_path_buf();
    for directory in [&home, &vault, &state_dir] {
        std::fs::create_dir_all(directory).unwrap();
    }
    WORKSPACE_FIXTURE.copy_into(&workspace);
    let env = EnvGuard::with(&[
        (VAULT_ENV, Some(vault.to_str().unwrap())),
        (HOME_ENV, Some(home.to_str().unwrap())),
        (USER_PROFILE_ENV, Some(home.to_str().unwrap())),
    ]);
    let projects = Arc::new(Projects::load(&state_dir));
    let project_id = projects.add(workspace.to_str().unwrap()).id;
    let bus = Arc::new(Bus::new());
    let exhausted = Arc::new(ExhaustedProvider {
        launches: AtomicUsize::new(0),
    });
    let fallback = ScriptedProvider::new(None, |_| Behaviour::ok());
    let runner: Arc<dyn ProcessRunner> = Arc::new(ScriptedProcessRunner::new());
    let config: Value = serde_json::from_str(CONFIG).unwrap();
    let sessions =
        SessionManager::load_with_runner(&state_dir, bus.clone(), projects.clone(), runner)
            .with_provider(EXHAUSTED, exhausted.clone())
            .with_provider(FALLBACK, fallback.clone())
            .with_providers_config(ProvidersConfig::from_config_json(&config).unwrap());
    let mut deps = NativeDeps::new(
        sessions,
        projects,
        bus,
        Arc::new(AlwaysAllow),
        Arc::new(LocalLock::default()),
        &state_dir,
        None,
    );
    deps.poll_interval = POLL;
    Setup {
        manager: NativeRunManager::new(deps),
        exhausted,
        fallback,
        project_id,
        state_dir,
        _root: root,
        _env: env,
    }
}

fn start_request(setup: &Setup) -> StartNativeRun {
    StartNativeRun {
        project_id: setup.project_id.clone(),
        template_id: Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join(TEMPLATE)
            .to_string_lossy()
            .to_string(),
        inputs: [(FEATURE_INPUT.to_string(), Value::from("routing"))].into(),
        ..StartNativeRun::default()
    }
}

fn log_lines(state_dir: &Path) -> Vec<Value> {
    std::fs::read_to_string(decisions_file(state_dir))
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

#[test]
fn a_stage_that_ends_on_a_quota_error_relaunches_once_on_the_next_provider() {
    let setup = setup("routing_native_fallback");
    let run_id = setup.manager.start(start_request(&setup)).unwrap();
    let view = setup.manager.wait_for(&run_id, SETTLE).unwrap();
    assert_eq!(view.status, NativeRunStatus::Done, "{:?}", view.reason);
    assert_eq!(setup.exhausted.launches.load(Ordering::SeqCst), 1);
    assert_eq!(setup.fallback.count(STAGE), 1);

    let now = aidp_gateway::time::now_ms();
    let cooldowns = load_cooldowns(&setup.state_dir, now);
    assert!(cooldowns[EXHAUSTED] > now + 20 * MINUTE_MS);

    let deadline = std::time::Instant::now() + SETTLE;
    let lines = loop {
        let lines = log_lines(&setup.state_dir);
        if lines.len() >= 4 || std::time::Instant::now() > deadline {
            break lines;
        }
        std::thread::sleep(POLL);
    };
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

#[test]
fn the_exhausted_provider_stays_out_of_the_next_run() {
    let setup = setup("routing_native_next_run");
    let first = setup.manager.start(start_request(&setup)).unwrap();
    setup.manager.wait_for(&first, SETTLE).unwrap();
    let before = setup.exhausted.launches.load(Ordering::SeqCst);
    let mut again = start_request(&setup);
    again.inputs = [(FEATURE_INPUT.to_string(), Value::from("routing-two"))].into();
    let second = setup.manager.start(again).unwrap();
    let view = setup.manager.wait_for(&second, SETTLE).unwrap();
    assert_eq!(view.status, NativeRunStatus::Done, "{:?}", view.reason);
    assert_eq!(setup.exhausted.launches.load(Ordering::SeqCst), before);
}
