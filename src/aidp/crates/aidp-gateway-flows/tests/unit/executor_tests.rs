//! Executor driven in-process: temp vault, fake sessions, scripted processes.
//! A restart is a second engine over the same directories and sessions.

use crate::flows::lock::workspace_key;
use crate::flows::recovery::resume_all;
use crate::flows::FlowEngine;
use crate::models::PendingAgentQuestion;
use crate::{
    flows::executor::{ticket_status_of, Executor},
    models::Ports,
};
use crate::{
    flows::registry::{
        classify_exit, FlowAction, ManagerSessions, Registry, SessionPort, SubprocessAction,
        WaitProbe,
    },
    models::{
        enums::{BuiltinAction, SessionStart},
        PipelineLaunch, ProbeContext, ProbeOutcome,
    },
};
use aidp_core::clock::Clock;
use aidp_core::id::IdGen;
use aidp_core::{
    models::process::ScriptedOutput,
    process_runner::{ProcessRunner, ScriptedProcessRunner},
};
use aidp_flows::{
    ActionOutcome, FlowDef, FlowState, FlowStatus, ManualRequest, Step, StepKind, StepStatus,
};
use aidp_gateway_base::bus::Bus;
use aidp_gateway_base::models::enums::engine::Engine;
use aidp_gateway_base::models::enums::session_status::SessionStatus;
use aidp_gateway_base::models::pr_workspace_holder::PrWorkspaceHolder;
use aidp_gateway_base::models::{
    action_context::ActionContext, budget_guard::BudgetGuard, enums::session_state::SessionState,
    project_ref::ProjectRef,
};
use aidp_gateway_base::models::{
    enums::flow_engine_error::FlowEngineError, flow_engine_config::FlowEngineConfig,
};
use aidp_gateway_base::models::{enums::workspace_kind::WorkspaceKind, workspace::Workspace};
use aidp_gateway_base::models::{launch::Launch, start_request::StartRequest};
use aidp_gateway_base::models::{local_lock::LocalLock, workspace_lock::WorkspaceLock};
use aidp_gateway_runs::pr_workspace_holder;
use aidp_gateway_sessions::projects::Projects;
use aidp_gateway_sessions::sessions::SessionManager;
use aidp_testkit::wait::wait_until;
use aidp_testkit::{env_guard::EnvGuard, temp_workspace::TempWorkspace};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const DEPLOY_APPROVAL_GATE: &str = "deploy_approval";
const MANUAL_LABEL: &str = "manual-0";
const MANUAL_BUSY_LINE: &str = "manual-0 not started: workspace busy";
const REPO: &str = "shared-repo";
const SERVICE: &str = "svc";
const ACTOR: &str = "alice";
const STEP_PREPARE: &str = "prepare";
const STEP_DEVELOP: &str = "develop";
const STEP_COOLDOWN: &str = "cooldown";
const STEP_APPROVE: &str = "approve";
const RUN_DONE: &str = "done";
const PURGE_CUTOFF: &str = "9999-01-01T00:00:00Z";
const RUN_WAITING_GATE: &str = "waiting_gate";
const RUN_UNKNOWN: &str = "mystery";
const WAIT_LIMIT: Duration = Duration::from_secs(10);
const SHORT_LOCK_WAIT: Duration = Duration::from_millis(60);
const START_EPOCH_MS: i64 = 1_790_000_000_000;
const MINUTE_MS: i64 = 61_000;
const WRITE_ACTION: &str = "write";
const COUNT_ACTION: &str = "count";
const SCRIPTED_PROBE: &str = "scripted";
const STEP_WATCH: &str = "watch";
const OUTPUT_CONCLUSION: &str = "conclusion";
const OUTPUT_SEEN: &str = "seen";
const STATE_POLLS: &str = "polls";
const CONCLUSION_SUCCESS: &str = "success";
const AUTONOMOUS_KEY: &str = "autonomous";
const AUTONOMOUS_OPT_OUT: bool = false;
const PIPELINE_TEMPLATE: &str = "dev-aidp";
const HOLDER_ACTION: &str = "holder-probe";
const INPUT_PR_TEXT: &str = "pr";
const INPUT_PR_NUMBER_VALUE: &str = "pr_number";
const PR_AS_TEXT: &str = "#41";
const PR_AS_TEXT_NUMBER: u64 = 41;
const PR_AS_NUMBER: u64 = 42;
const STEP_HOLDER: &str = "holder-step";
const EXECUTION_KEY: &str = "TEST-91-run-a";
const STEP_MERGE_ID: &str = "merge";
const MERGE_TICKET: &str = "LOC-77";
const MERGE_OUTPUT_MERGED: &str = "merged";
const MERGE_OUTPUT_CONFLICT: &str = "conflict";
const SIBLING_EXECUTION_KEY: &str = "TEST-91-run-b";
const BUSINESS_TICKET_KEY: &str = "TEST-91";
const EXECUTION_FLOW: &str = "test-flow";
const DENIED_SHELL_COMMAND: &str = "rm";
const DENIED_MCP_SERVER: &str = "documents";
const DENIED_MCP_TOOL: &str = "delete";
const UNSUPPORTED_MCP_DEFINITION: &str = "unsupported-definition";
const MANAGER_TICKET_KEY: &str = "TEST-21";
const STORAGE_PROBE_SQL: &str = "CREATE TEMP TABLE storage_log (tbl TEXT NOT NULL, row_bytes INTEGER NOT NULL, state_bytes INTEGER NOT NULL, runtime_bytes INTEGER NOT NULL, state_same INTEGER NOT NULL, runtime_same INTEGER NOT NULL); \
CREATE TEMP TRIGGER storage_flows_insert AFTER INSERT ON main.flows BEGIN INSERT INTO storage_log VALUES ('flows', COALESCE(length(CAST(new.state AS BLOB)), 0) + COALESCE(length(CAST(new.runtime AS BLOB)), 0), COALESCE(length(CAST(new.state AS BLOB)), 0), COALESCE(length(CAST(new.runtime AS BLOB)), 0), 0, 0); END; \
CREATE TEMP TRIGGER storage_flows_update AFTER UPDATE ON main.flows BEGIN INSERT INTO storage_log VALUES ('flows', COALESCE(length(CAST(new.state AS BLOB)), 0) + COALESCE(length(CAST(new.runtime AS BLOB)), 0), COALESCE(length(CAST(new.state AS BLOB)), 0), COALESCE(length(CAST(new.runtime AS BLOB)), 0), new.state IS old.state, new.runtime IS old.runtime); END; \
CREATE TEMP TRIGGER storage_cold_insert AFTER INSERT ON main.flow_cold BEGIN INSERT INTO storage_log VALUES ('flow_cold', COALESCE(length(CAST(new.def AS BLOB)), 0) + length(CAST(new.ticket AS BLOB)), 0, 0, 0, 0); END; \
CREATE TEMP TRIGGER storage_cold_update AFTER UPDATE ON main.flow_cold BEGIN INSERT INTO storage_log VALUES ('flow_cold', COALESCE(length(CAST(new.def AS BLOB)), 0) + length(CAST(new.ticket AS BLOB)), 0, 0, 0, 0); END; \
CREATE TEMP TRIGGER storage_journal_insert AFTER INSERT ON main.flow_journal BEGIN INSERT INTO storage_log VALUES ('flow_journal', length(new.line) + length(new.at) + length(new.key), 0, 0, 0, 0); END;";
const STORAGE_REPORT_SQL: &str = "SELECT tbl, count(*), sum(row_bytes), sum(state_bytes), sum(runtime_bytes), sum(state_same), sum(runtime_same) FROM storage_log GROUP BY tbl ORDER BY tbl";
const STORAGE_FLOW_KEY: &str = "LOC-60";
const IDLE_TICKS: usize = 5;
const STATUS_SYNC_KEY: &str = "LOC-61";
const PURGE_KEY: &str = "LOC-63";
const OLD_FLOW_AGE_MS: i64 = 100 * 24 * 60 * 60 * 1000;
const EXECUTION_FLOW_YAML: &str = include_str!("../fixtures/flows/test-flow.yaml");

#[test]
fn it_execution_request_recovers_a_state_persisted_before_start_event() {
    let harness = Harness::new(EXECUTION_KEY);
    let engine = harness.engine();
    let request = execution_request(false, true);
    let mut state = FlowState::new(
        EXECUTION_KEY,
        FlowDef::from_yaml(EXECUTION_FLOW_YAML).unwrap(),
    );
    state.settings.extend(
        request
            .settings
            .as_ref()
            .unwrap()
            .as_object()
            .unwrap()
            .clone(),
    );
    let runtime = crate::models::Runtime {
        start_request: Some(request.clone()),
        ..Default::default()
    };
    engine
        .executor()
        .store
        .save_runtime(REPO, EXECUTION_KEY, &runtime)
        .unwrap();
    engine
        .executor()
        .store
        .save_state(REPO, &state, &engine.executor().now())
        .unwrap();
    let restarted = harness.engine();
    restarted.start_request(request).unwrap();
    wait_step(
        &restarted,
        EXECUTION_KEY,
        STEP_APPROVE,
        StepStatus::WaitingHuman,
    );
    assert_eq!(harness.runs.load(Ordering::SeqCst), 1);
    restarted.abort(EXECUTION_KEY, ACTOR).unwrap();
}

fn execution_request(
    pipeline: bool,
    human: bool,
) -> aidp_gateway_base::models::ticket_flow_request::TicketFlowRequest {
    aidp_gateway_base::models::ticket_flow_request::TicketFlowRequest {
        execution_key: Some(EXECUTION_KEY.to_string()),
        ticket: ticket(BUSINESS_TICKET_KEY),
        flow: Some(EXECUTION_FLOW.to_string()),
        settings: settings(pipeline, false, human),
        policy: Some(
            aidp_gateway_base::models::flow_execution_policy::FlowExecutionPolicy {
                provider: Some(aidp_agents::config::CLAUDE_PROVIDER.to_string()),
                permission_mode: Some(
                    aidp_agents::models::enums::permission_mode::PermissionMode::DontAsk
                        .as_wire_str()
                        .to_string(),
                ),
                limits: aidp_gateway_base::models::mcp_launch_limits::McpLaunchLimits {
                    strict_mcp_config: Some(true),
                    mcp_servers: Some(Vec::new()),
                    denied_shell_commands: vec![DENIED_SHELL_COMMAND.to_string()],
                    denied_mcp_tools: BTreeMap::from([(
                        DENIED_MCP_SERVER.to_string(),
                        vec![DENIED_MCP_TOOL.to_string()],
                    )]),
                    ..Default::default()
                },
                headless: true,
                ..Default::default()
            },
        ),
        entry: None,
    }
}

#[test]
fn it_execution_request_is_idempotent_concurrently_after_completion_and_restart() {
    let harness = Harness::new(EXECUTION_KEY);
    let engine = harness.engine();
    let request = execution_request(false, true);
    std::thread::scope(|scope| {
        let tasks: Vec<_> = (0..6)
            .map(|_| scope.spawn(|| engine.start_request(request.clone()).unwrap()))
            .collect();
        for task in tasks {
            assert_eq!(task.join().unwrap().key, EXECUTION_KEY);
        }
    });
    wait_step(
        &engine,
        EXECUTION_KEY,
        STEP_APPROVE,
        StepStatus::WaitingHuman,
    );
    assert_eq!(harness.runs.load(Ordering::SeqCst), 1);
    engine.approve(EXECUTION_KEY, STEP_APPROVE, ACTOR).unwrap();
    wait_until(RUN_DONE, WAIT_LIMIT, || {
        run_status(&engine, EXECUTION_KEY) == FlowStatus::Done
    });
    wait_until(RUN_DONE, WAIT_LIMIT, || engine.executor().is_idle());
    let restarted = harness.engine();
    let state = restarted.start_request(request.clone()).unwrap();
    assert_eq!(state.status, FlowStatus::Done);
    assert_eq!(state.ticket, ticket(BUSINESS_TICKET_KEY));
    assert_eq!(harness.runs.load(Ordering::SeqCst), 2);
    let mut changed = request;
    changed.policy.as_mut().unwrap().autonomous = true;
    assert!(conflict_of(&restarted.start_request(changed).unwrap_err()));
}

#[test]
fn a_retried_start_of_a_purged_flow_conflicts_and_its_view_says_purged() {
    let harness = Harness::new("executor_purged_replay");
    let engine = harness.engine();
    let request = execution_request(false, true);
    engine.start_request(request.clone()).unwrap();
    wait_step(
        &engine,
        EXECUTION_KEY,
        STEP_APPROVE,
        StepStatus::WaitingHuman,
    );
    engine.approve(EXECUTION_KEY, STEP_APPROVE, ACTOR).unwrap();
    wait_until(RUN_DONE, WAIT_LIMIT, || {
        run_status(&engine, EXECUTION_KEY) == FlowStatus::Done
    });
    wait_until(RUN_DONE, WAIT_LIMIT, || engine.executor().is_idle());
    assert!(engine.view(EXECUTION_KEY).unwrap()["detailPurged"].is_null());
    let purged = engine
        .executor()
        .store()
        .purge_details(PURGE_CUTOFF, 10)
        .unwrap();
    assert_eq!(purged, vec![EXECUTION_KEY.to_string()]);

    let error = engine.start_request(request).unwrap_err();

    assert!(conflict_of(&error), "{error}");
    assert_eq!(engine.view(EXECUTION_KEY).unwrap()["detailPurged"], true);
}

#[test]
fn a_retried_start_with_another_executor_conflicts() {
    let harness = Harness::new("executor_mode_conflict");
    let engine = harness.engine();
    let request = execution_request(false, true);
    engine.start_request(request.clone()).unwrap();
    let mut external = request;
    external.policy.as_mut().unwrap().executor =
        aidp_gateway_base::models::enums::flow_executor_mode::FlowExecutorMode::External;

    let error = engine.start_request(external).unwrap_err();

    assert!(conflict_of(&error), "{error}");
}

#[test]
fn it_sibling_executions_keep_ticket_identity_and_override_pipeline_policy() {
    let harness = Harness::new(SIBLING_EXECUTION_KEY);
    let engine = harness.engine();
    let request = execution_request(true, false);
    engine.start_request(request.clone()).unwrap();
    let mut sibling = request;
    sibling.execution_key = Some(SIBLING_EXECUTION_KEY.to_string());
    engine.start_request(sibling).unwrap();
    wait_until(STEP_DEVELOP, WAIT_LIMIT, || {
        harness.sessions.launch_count() == 2
    });
    let launches = harness.sessions.launches.lock().unwrap().clone();
    for launch in launches {
        assert_eq!(launch.ticket_key, BUSINESS_TICKET_KEY);
        assert!(!launch.autonomous);
        assert_eq!(launch.auto_approve_gates, Some(Vec::new()));
        assert_eq!(
            launch.provider.as_deref(),
            Some(aidp_agents::config::CLAUDE_PROVIDER)
        );
        assert!(launch.headless);
        let start = crate::flows::registry::pipeline_start_request(&launch);
        assert!(start.headless);
        assert_eq!(start.target.as_deref(), Some(BUSINESS_TICKET_KEY));
        assert_eq!(start.worktree.as_deref(), Some(launch.key.as_str()));
        assert_eq!(start.limits.strict_mcp_config, Some(true));
        assert_eq!(start.limits.mcp_servers, Some(Vec::new()));
        assert_eq!(
            start.limits.denied_shell_commands,
            vec![DENIED_SHELL_COMMAND.to_string()]
        );
        assert_eq!(
            start.limits.denied_mcp_tools[DENIED_MCP_SERVER],
            vec![DENIED_MCP_TOOL.to_string()]
        );
        assert_eq!(
            start.permission_mode.as_deref(),
            Some(
                aidp_agents::models::enums::permission_mode::PermissionMode::DontAsk.as_wire_str()
            )
        );
    }
    assert_ne!(
        harness.sessions.workspace_keys()[0],
        harness.sessions.workspace_keys()[1]
    );
    engine.abort(EXECUTION_KEY, ACTOR).unwrap();
    engine.abort(SIBLING_EXECUTION_KEY, ACTOR).unwrap();
}

#[test]
fn it_unsupported_mcp_definitions_are_refused_before_flow_persistence() {
    let harness = Harness::new(UNSUPPORTED_MCP_DEFINITION);
    let engine = harness.engine();
    let mut request = execution_request(false, false);
    request.policy.as_mut().unwrap().limits.mcp_servers =
        Some(vec![json!(UNSUPPORTED_MCP_DEFINITION)]);
    let error = engine.start_request(request).unwrap_err();
    assert_eq!(
        error.to_string(),
        aidp_agents::models::constants::launch_policy::UNSUPPORTED_MCP_DEFINITIONS
    );
    assert!(engine.list(None, None).is_empty());
}

/// Counts how many times it ran, optionally holding the workspace while it does.
struct CountingAction {
    runs: Arc<AtomicUsize>,
    writes: bool,
}

impl FlowAction for CountingAction {
    fn writes(&self) -> bool {
        self.writes
    }

    fn run(&self, _context: &ActionContext<'_>, _with: &BTreeMap<String, Value>) -> ActionOutcome {
        self.runs.fetch_add(1, Ordering::SeqCst);
        ActionOutcome::Ok(BTreeMap::new())
    }
}

/// Records the holder file as it exists while the action runs, for one pull request.
struct HolderProbeAction {
    vault: PathBuf,
    number: u64,
    seen: Arc<Mutex<Option<PrWorkspaceHolder>>>,
}

impl FlowAction for HolderProbeAction {
    fn writes(&self) -> bool {
        true
    }

    fn run(&self, _context: &ActionContext<'_>, _with: &BTreeMap<String, Value>) -> ActionOutcome {
        *self.seen.lock().unwrap() = pr_workspace_holder::read(&self.vault, REPO, self.number);
        ActionOutcome::Ok(BTreeMap::new())
    }
}

/// Satisfied at once with a conclusion, or on the second poll echoing the state it kept.
struct ScriptedProbe {
    immediate: bool,
}

impl WaitProbe for ScriptedProbe {
    fn poll(&self, context: &ProbeContext, _with: &BTreeMap<String, Value>) -> ProbeOutcome {
        if self.immediate {
            let outputs =
                BTreeMap::from([(OUTPUT_CONCLUSION.to_string(), json!(CONCLUSION_SUCCESS))]);
            return ProbeOutcome::done(outputs);
        }
        match &context.last_state {
            None => ProbeOutcome::pending(Some(json!({ STATE_POLLS: 1 }))),
            Some(state) => {
                let outputs = BTreeMap::from([(OUTPUT_SEEN.to_string(), state.clone())]);
                ProbeOutcome::done(outputs)
            }
        }
    }
}

/// A clock the test moves by hand.
struct ManualClock(AtomicI64);

impl ManualClock {
    fn advance(&self, millis: i64) {
        self.0.fetch_add(millis, Ordering::SeqCst);
    }
}

impl Clock for ManualClock {
    fn now_utc(&self) -> chrono::DateTime<chrono::Utc> {
        chrono::DateTime::from_timestamp_millis(self.now_ms()).expect("valid timestamp")
    }

    fn now_rfc3339(&self) -> String {
        aidp_util::time::iso_millis(self.now_utc())
    }

    fn now_ms(&self) -> i64 {
        self.0.load(Ordering::SeqCst)
    }
}

/// Unique ids, so two launches never share an inputs file.
struct CountingIds(AtomicUsize);

impl IdGen for CountingIds {
    fn new_run_id(&self, _clock: &dyn Clock) -> String {
        format!("id{}", self.0.fetch_add(1, Ordering::SeqCst))
    }
}

struct Switch(Arc<AtomicBool>, Arc<Ceiling>);

/// The per-ticket ceiling a test turns on; `raised` counts the approvals that lifted it.
#[derive(Default)]
struct Ceiling {
    hit: AtomicBool,
    raised: AtomicUsize,
}

impl BudgetGuard for Switch {
    fn allows(&self, _template: &str) -> bool {
        self.0.load(Ordering::SeqCst)
    }

    fn ticket_ceiling(
        &self,
        _ticket: &str,
    ) -> Option<aidp_gateway_base::models::ceiling_hit::CeilingHit> {
        self.1.hit.load(Ordering::SeqCst).then(|| {
            aidp_gateway_base::models::ceiling_hit::CeilingHit {
                what: "tokens",
                used: 12,
                limit: 10,
                prompt: "Plafond atteint".to_string(),
            }
        })
    }

    fn raise_ticket_ceiling(&self, _ticket: &str) -> anyhow::Result<()> {
        self.1.raised.fetch_add(1, Ordering::SeqCst);
        self.1.hit.store(false, Ordering::SeqCst);
        Ok(())
    }
}

#[derive(Clone, PartialEq)]
enum FakeSession {
    Running,
    Ended(String),
    Gone,
}

/// Sessions that live in memory and survive an engine "restart".
struct FakeSessions {
    vault: PathBuf,
    lock: Arc<LocalLock>,
    sessions: Mutex<BTreeMap<String, (FakeSession, String)>>,
    launches: Mutex<Vec<PipelineLaunch>>,
    paused: Mutex<Vec<String>>,
    question: Mutex<Option<PendingAgentQuestion>>,
    outputs: Mutex<BTreeMap<String, Value>>,
}

impl FakeSessions {
    fn finish(&self, session_id: &str, run_status: &str) {
        let mut sessions = self.sessions.lock().unwrap();
        let entry = sessions.get_mut(session_id).expect("known session");
        entry.0 = FakeSession::Ended(run_status.to_string());
        self.lock.release(&entry.1);
    }

    /// Ends a session as a failed run that the host could still resume.
    fn pause(&self, session_id: &str) {
        self.finish(session_id, "failed");
        self.paused.lock().unwrap().push(session_id.to_string());
    }

    fn forget(&self, session_id: &str) {
        let mut sessions = self.sessions.lock().unwrap();
        let entry = sessions.get_mut(session_id).expect("known session");
        entry.0 = FakeSession::Gone;
        self.lock.release(&entry.1);
    }

    fn launch_count(&self) -> usize {
        self.launches.lock().unwrap().len()
    }

    fn session_of(&self, index: usize) -> String {
        format!("s{index}")
    }

    fn workspace_keys(&self) -> Vec<String> {
        self.sessions
            .lock()
            .unwrap()
            .values()
            .map(|(_, key)| key.clone())
            .collect()
    }

    fn is_running(&self, session_id: &str) -> bool {
        self.sessions
            .lock()
            .unwrap()
            .get(session_id)
            .is_some_and(|(state, _)| *state == FakeSession::Running)
    }
}

impl SessionPort for FakeSessions {
    fn project_for(&self, _ticket: &Value) -> Option<ProjectRef> {
        Some(ProjectRef {
            id: "p1".to_string(),
            path: self.vault.clone(),
            repo: REPO.to_string(),
        })
    }

    fn start(&self, launch: &PipelineLaunch) -> anyhow::Result<SessionStart> {
        let key = workspace_key(&self.vault, &launch.project.repo, &launch.key);
        if !self.lock.try_acquire(&key) {
            return Ok(SessionStart::Busy);
        }
        let mut sessions = self.sessions.lock().unwrap();
        let id = format!("s{}", sessions.len());
        sessions.insert(id.clone(), (FakeSession::Running, key));
        self.launches.lock().unwrap().push(launch.clone());
        Ok(SessionStart::Started(id))
    }

    fn live_run_of(&self, execution_key: &str, ticket_key: &str, step: &str) -> Option<String> {
        let launches = self.launches.lock().unwrap();
        (0..launches.len())
            .filter(|index| {
                launches[*index].key == execution_key
                    && launches[*index].ticket_key == ticket_key
                    && launches[*index].step == step
            })
            .map(|index| self.session_of(index))
            .find(|id| self.is_running(id))
    }

    fn state(&self, session_id: &str) -> SessionState {
        let sessions = self.sessions.lock().unwrap();
        match sessions.get(session_id).map(|(state, _)| state.clone()) {
            Some(FakeSession::Running) => SessionState::Running,
            Some(FakeSession::Ended(run_status)) => SessionState::Ended {
                run_status: run_status.into(),
                outputs: self.outputs.lock().unwrap().clone(),
            },
            Some(FakeSession::Gone) | None => SessionState::Gone,
        }
    }

    fn resume_paused(&self, session_id: &str) -> bool {
        let mut paused = self.paused.lock().unwrap();
        let Some(position) = paused.iter().position(|id| id == session_id) else {
            return false;
        };
        paused.remove(position);
        let mut sessions = self.sessions.lock().unwrap();
        let entry = sessions.get_mut(session_id).expect("known session");
        assert!(self.lock.try_acquire(&entry.1));
        entry.0 = FakeSession::Running;
        true
    }

    fn pending_question(&self, _session_id: &str) -> Option<PendingAgentQuestion> {
        self.question.lock().unwrap().clone()
    }

    fn cancel(&self, session_id: &str) {
        self.finish(session_id, "cancelled");
    }
}

struct Harness {
    workspace: TempWorkspace,
    sessions: Arc<FakeSessions>,
    clock: Arc<ManualClock>,
    budget: Arc<AtomicBool>,
    ceiling: Arc<Ceiling>,
    bus: Arc<Bus>,
    runs: Arc<AtomicUsize>,
    writes: Arc<AtomicUsize>,
    restore: Mutex<Option<Arc<dyn FlowAction>>>,
    policy: Mutex<Option<Arc<dyn FlowAction>>>,
}

impl Harness {
    fn new(tag: &str) -> Self {
        let workspace = TempWorkspace::new(tag);
        let vault = workspace.child("vault");
        std::fs::create_dir_all(&vault).unwrap();
        let lock = Arc::new(LocalLock::default());
        Harness {
            sessions: Arc::new(FakeSessions {
                vault,
                lock,
                sessions: Mutex::new(BTreeMap::new()),
                launches: Mutex::new(Vec::new()),
                paused: Mutex::new(Vec::new()),
                question: Mutex::new(None),
                outputs: Mutex::new(BTreeMap::new()),
            }),
            workspace,
            clock: Arc::new(ManualClock(AtomicI64::new(START_EPOCH_MS))),
            budget: Arc::new(AtomicBool::new(true)),
            ceiling: Arc::new(Ceiling::default()),
            bus: Arc::new(Bus::new()),
            runs: Arc::new(AtomicUsize::new(0)),
            writes: Arc::new(AtomicUsize::new(0)),
            restore: Mutex::new(None),
            policy: Mutex::new(None),
        }
    }

    fn engine(&self) -> Arc<FlowEngine> {
        self.engine_with_probe(None)
    }

    fn engine_with_probe(&self, probe: Option<ScriptedProbe>) -> Arc<FlowEngine> {
        let mut registry = Registry::with_builtins();
        if let Some(probe) = probe {
            registry.register_probe(SCRIPTED_PROBE, Arc::new(probe));
        }
        registry.register_action(
            COUNT_ACTION,
            Arc::new(CountingAction {
                runs: self.runs.clone(),
                writes: false,
            }),
        );
        registry.register_action(
            WRITE_ACTION,
            Arc::new(CountingAction {
                runs: self.writes.clone(),
                writes: true,
            }),
        );
        if let Some(policy) = self.policy.lock().unwrap().clone() {
            registry.register_action(aidp_flows::models::constants::merge::POLICY_ACTION, policy);
        }
        if let Some(restore) = self.restore.lock().unwrap().clone() {
            registry.register_action(
                aidp_gateway_base::models::constants::flow_actions::ACTION_GIT_RESTORE,
                restore,
            );
        }
        let ports = Ports {
            sessions: self.sessions.clone(),
            budget: Arc::new(Switch(self.budget.clone(), self.ceiling.clone())),
            lock: self.sessions.lock.clone(),
            bus: self.bus.clone(),
            clock: self.clock.clone(),
            ids: Arc::new(CountingIds(AtomicUsize::new(0))),
            runner: Arc::new(ScriptedProcessRunner::new()),
            lock_wait: SHORT_LOCK_WAIT,
        };
        let config = FlowEngineConfig {
            flow_dirs: vec![PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/flows")],
            ..FlowEngineConfig::default()
        };
        FlowEngine::new(
            self.sessions.vault.clone(),
            self.workspace.child("state"),
            registry,
            ports,
            config,
        )
    }
}

fn ticket(key: &str) -> Value {
    json!({ "key": key, "service": SERVICE, "source": "jira" })
}

fn step_status(engine: &FlowEngine, key: &str, step: &str) -> Option<StepStatus> {
    engine.get(key).ok()?.steps.get(step).map(|s| s.status)
}

fn run_status(engine: &FlowEngine, key: &str) -> FlowStatus {
    engine.get(key).unwrap().status
}

/// Waits until the executor recorded the effect, so a "restart" never overlaps its work.
fn wait_effect(engine: &FlowEngine, key: &str, effect: &str) {
    wait_until(&format!("effect {effect}"), WAIT_LIMIT, || {
        engine
            .get(key)
            .is_ok_and(|state| state.effects_applied.contains(effect))
    });
    wait_until("the engine to go idle", WAIT_LIMIT, || {
        engine.executor().is_idle()
    });
}

fn wait_step(engine: &FlowEngine, key: &str, step: &str, status: StepStatus) {
    wait_until(&format!("{step} to be {status:?}"), WAIT_LIMIT, || {
        step_status(engine, key, step) == Some(status)
    });
}

fn conflict_of(error: &anyhow::Error) -> bool {
    matches!(
        FlowEngineError::of(error),
        Some(FlowEngineError::Conflict { .. })
    )
}

fn settings(pipeline: bool, wait: bool, human: bool) -> Option<Value> {
    Some(json!({ "with_pipeline": pipeline, "with_wait": wait, "with_human": human }))
}

fn single_step_flow(step: Step) -> FlowDef {
    FlowDef {
        id: "inline".to_string(),
        version: 1,
        steps: vec![step],
        ..FlowDef::default()
    }
}

fn wait_step_def(id: &str, probe: &str) -> Step {
    Step {
        use_: Some(probe.to_string()),
        ..Step::new(id, StepKind::Wait)
    }
}

fn action_step(id: &str, name: &str) -> Step {
    Step {
        use_: Some(name.to_string()),
        ..Step::new(id, StepKind::Action)
    }
}

#[test]
fn it_full_run_goes_through_pipeline_human_and_noop_steps() {
    let harness = Harness::new("flows_full_run");
    let engine = harness.engine();
    engine
        .start(ticket("LOC-1"), Some("test-flow"), None)
        .unwrap();

    wait_step(&engine, "LOC-1", STEP_DEVELOP, StepStatus::Running);
    wait_until("the session", WAIT_LIMIT, || {
        harness.sessions.launch_count() == 1
    });
    harness
        .sessions
        .finish(&harness.sessions.session_of(0), RUN_DONE);
    resume_all(&engine);

    wait_step(&engine, "LOC-1", STEP_APPROVE, StepStatus::WaitingHuman);
    assert_eq!(run_status(&engine, "LOC-1"), FlowStatus::WaitingHuman);
    let inbox = engine.inbox_entries();
    assert_eq!(inbox.len(), 1);
    assert_eq!(
        inbox[0].kind,
        aidp_gateway_base::models::enums::inbox_kind::InboxKind::Human
    );

    engine.approve("LOC-1", STEP_APPROVE, ACTOR).unwrap();
    wait_until("the run to end", WAIT_LIMIT, || {
        run_status(&engine, "LOC-1") == FlowStatus::Done
    });
    assert_eq!(harness.runs.load(Ordering::SeqCst), 2);
    assert!(engine.inbox_entries().is_empty());

    let journal = engine.journal("LOC-1").unwrap();
    assert!(journal
        .iter()
        .any(|l| l.line.contains(ACTOR) && l.line.contains("approve")));
    wait_until("the lifecycle events", WAIT_LIMIT, || {
        let events: Vec<String> = harness
            .bus
            .recent(200, 0)
            .iter()
            .filter_map(|e| e["type"].as_str().map(str::to_string))
            .collect();
        [
            "flow.started",
            "flow.step_changed",
            "flow.waiting_you",
            "flow.ended",
        ]
        .iter()
        .all(|expected| events.iter().any(|event| event == expected))
    });
}

#[test]
fn a_run_ending_in_a_status_the_flow_does_not_know_escalates_the_step() {
    for status in [RUN_WAITING_GATE, RUN_UNKNOWN] {
        let harness = Harness::new("flows_unknown_run_status");
        let engine = harness.engine();
        engine
            .start(ticket("LOC-1"), Some("test-flow"), None)
            .unwrap();
        wait_step(&engine, "LOC-1", STEP_DEVELOP, StepStatus::Running);
        wait_until("the session", WAIT_LIMIT, || {
            harness.sessions.launch_count() == 1
        });
        harness
            .sessions
            .finish(&harness.sessions.session_of(0), status);
        resume_all(&engine);
        wait_step(&engine, "LOC-1", STEP_DEVELOP, StepStatus::Escalated);
        let journal = engine.journal("LOC-1").unwrap();
        assert!(
            journal.iter().any(|line| line.line.contains(status)),
            "{status}"
        );
    }
}

#[test]
fn a_full_flow_run_reports_what_it_writes_to_the_flow_tables() {
    let harness = Harness::new("flows_storage_report");
    let engine = harness.engine();
    let database = engine.executor().store().database().unwrap();
    database
        .write(|transaction| Ok(transaction.execute_batch(STORAGE_PROBE_SQL)?))
        .unwrap();
    let transactions_before = database.io_counts().1;

    engine
        .start(ticket(STORAGE_FLOW_KEY), Some(EXECUTION_FLOW), None)
        .unwrap();
    wait_step(&engine, STORAGE_FLOW_KEY, STEP_DEVELOP, StepStatus::Running);
    wait_until("the session", WAIT_LIMIT, || {
        harness.sessions.launch_count() == 1
    });
    harness
        .sessions
        .finish(&harness.sessions.session_of(0), RUN_DONE);
    resume_all(&engine);
    wait_step(
        &engine,
        STORAGE_FLOW_KEY,
        STEP_APPROVE,
        StepStatus::WaitingHuman,
    );
    for _ in 0..IDLE_TICKS {
        resume_all(&engine);
    }
    engine
        .approve(STORAGE_FLOW_KEY, STEP_APPROVE, ACTOR)
        .unwrap();
    wait_until("the run to end", WAIT_LIMIT, || {
        run_status(&engine, STORAGE_FLOW_KEY) == FlowStatus::Done
    });
    wait_until("the engine to go idle", WAIT_LIMIT, || {
        engine.executor().is_idle()
    });

    let transactions = database.io_counts().1 - transactions_before;
    let rows: Vec<(String, i64, i64, i64, i64, i64, i64)> = database
        .read_writer(|connection| {
            let mut statement = connection.prepare(STORAGE_REPORT_SQL)?;
            let rows = statement
                .query_map([], |row| {
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        row.get(4)?,
                        row.get(5)?,
                        row.get(6)?,
                    ))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(rows)
        })
        .unwrap();
    println!("flow storage: {transactions} write transactions");
    for (table, writes, bytes, state, runtime, state_same, runtime_same) in &rows {
        println!(
            "flow storage: {table}: {writes} row writes, {bytes} bytes (state {state}, runtime {runtime}), {state_same} unchanged state writes, {runtime_same} unchanged runtime writes"
        );
    }
    let finished = engine.get(STORAGE_FLOW_KEY).unwrap();
    println!(
        "flow storage: final state {} bytes: stack {}, steps {}, effects_applied {}, def {}, ticket {}",
        serde_json::to_string(&finished).unwrap().len(),
        serde_json::to_string(&finished.stack).unwrap().len(),
        serde_json::to_string(&finished.steps).unwrap().len(),
        serde_json::to_string(&finished.effects_applied).unwrap().len(),
        serde_json::to_string(&finished.def).unwrap().len(),
        serde_json::to_string(&finished.ticket).unwrap().len(),
    );
    assert!(transactions > 0);
    assert!(rows.iter().any(|row| row.0 == "flows"));
    assert!(rows.iter().any(|row| row.0 == "flow_journal"));
}

#[test]
fn it_flow_status_sync_journals_and_publishes_the_ticket_move() {
    let harness = Harness::new("flows_status_sync");
    let vault = harness.sessions.vault.clone();
    aidp_tickets::testing::bind_state_dir(&vault, &harness.workspace.child("state"));
    aidp_tickets::testing::seed_ticket(
        &vault,
        &aidp_tickets::testing::sample_ticket(STATUS_SYNC_KEY, SERVICE),
        aidp_tickets::testing::DEFAULT_BODY,
    );
    let engine = harness.engine();
    engine
        .start(ticket(STATUS_SYNC_KEY), Some(EXECUTION_FLOW), None)
        .unwrap();
    wait_step(&engine, STATUS_SYNC_KEY, STEP_DEVELOP, StepStatus::Running);

    let moves: Vec<_> = aidp_tickets::ledger::read(&vault, Some(STATUS_SYNC_KEY), 10)
        .into_iter()
        .map(|event| (event.from, event.to, event.actor))
        .collect();
    assert_eq!(
        moves,
        vec![(
            Some(aidp_tickets::model::Status::Todo),
            aidp_tickets::model::Status::InProgress,
            aidp_tickets::model::Actor::Flow
        )]
    );
    let published: Vec<_> = harness
        .bus
        .recent(200, 0)
        .into_iter()
        .filter(|event| {
            event["type"] == json!("ticket.status")
                && event["data"]["key"] == json!(STATUS_SYNC_KEY)
        })
        .map(|event| event["data"]["status"].clone())
        .collect();
    assert_eq!(published, vec![json!("in-progress")]);
}

#[test]
fn it_pipeline_inputs_are_written_as_ascii_escaped_json() {
    let harness = Harness::new("flows_inputs");
    let engine = harness.engine();
    engine
        .start(ticket("LOC-2"), Some("test-flow"), None)
        .unwrap();
    wait_until("the session", WAIT_LIMIT, || {
        harness.sessions.launch_count() == 1
    });

    let launch = harness.sessions.launches.lock().unwrap()[0].clone();
    let text = std::fs::read_to_string(&launch.inputs_file).unwrap();
    assert!(text.is_ascii());
    assert!(text.contains("D\\u00e9veloppement"));
    let parsed: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(parsed["label"], "Développement ébauche");
    assert_eq!(parsed["feature"], "LOC-2");
    assert_eq!(launch.step, STEP_DEVELOP);
}

fn first_launch_autonomous(tag: &str, key: &str, with: BTreeMap<String, Value>) -> bool {
    let harness = Harness::new(tag);
    let engine = harness.engine();
    let step = Step {
        use_: Some(PIPELINE_TEMPLATE.to_string()),
        with,
        ..Step::new(STEP_DEVELOP, StepKind::Pipeline)
    };
    engine
        .start_with_def(ticket(key), single_step_flow(step), None)
        .unwrap();
    wait_until("the session", WAIT_LIMIT, || {
        harness.sessions.launch_count() == 1
    });
    let autonomous = harness.sessions.launches.lock().unwrap()[0].autonomous;
    autonomous
}

#[test]
fn pipeline_step_is_autonomous_when_the_key_is_absent() {
    assert!(first_launch_autonomous(
        "flows_auto_default",
        "LOC-30",
        BTreeMap::new()
    ));
}

#[test]
fn pipeline_step_explicit_false_stays_not_autonomous() {
    let with = BTreeMap::from([(AUTONOMOUS_KEY.to_string(), Value::Bool(AUTONOMOUS_OPT_OUT))]);
    assert!(!first_launch_autonomous("flows_auto_false", "LOC-31", with));
}

#[test]
fn it_second_start_for_the_same_ticket_conflicts_with_the_existing_run() {
    let harness = Harness::new("flows_single_run");
    let engine = harness.engine();
    engine
        .start(ticket("LOC-3"), Some("test-flow"), None)
        .unwrap();

    let error = engine
        .start(ticket("LOC-3"), Some("test-flow"), None)
        .unwrap_err();
    match FlowEngineError::of(&error) {
        Some(FlowEngineError::Conflict { existing, .. }) => {
            let existing = existing.as_ref().expect("the existing run");
            assert_eq!(existing["key"], "LOC-3");
        }
        other => panic!("expected a conflict, got {other:?}"),
    }
}

#[test]
fn it_decision_on_a_step_that_is_not_waiting_conflicts() {
    let harness = Harness::new("flows_wrong_state");
    let engine = harness.engine();
    engine
        .start(ticket("LOC-4"), Some("test-flow"), None)
        .unwrap();
    wait_step(&engine, "LOC-4", STEP_DEVELOP, StepStatus::Running);

    let error = engine.approve("LOC-4", STEP_APPROVE, ACTOR).unwrap_err();
    assert!(conflict_of(&error));
    let error = engine.approve("LOC-4", STEP_DEVELOP, ACTOR).unwrap_err();
    assert!(conflict_of(&error));
    let missing = engine.approve("LOC-404", STEP_APPROVE, ACTOR).unwrap_err();
    assert!(matches!(
        FlowEngineError::of(&missing),
        Some(FlowEngineError::NotFound(_))
    ));
}

#[test]
fn it_pause_lets_the_running_step_finish_then_stops() {
    let harness = Harness::new("flows_pause");
    let engine = harness.engine();
    engine
        .start(ticket("LOC-5"), Some("test-flow"), None)
        .unwrap();
    wait_step(&engine, "LOC-5", STEP_DEVELOP, StepStatus::Running);

    engine.pause("LOC-5", ACTOR).unwrap();
    assert_eq!(run_status(&engine, "LOC-5"), FlowStatus::Pausing);
    harness
        .sessions
        .finish(&harness.sessions.session_of(0), RUN_DONE);
    resume_all(&engine);

    wait_until("the run to pause", WAIT_LIMIT, || {
        run_status(&engine, "LOC-5") == FlowStatus::Paused
    });
    assert_eq!(
        step_status(&engine, "LOC-5", STEP_DEVELOP),
        Some(StepStatus::Done)
    );
    assert_eq!(step_status(&engine, "LOC-5", STEP_APPROVE), None);

    engine.resume("LOC-5", ACTOR).unwrap();
    wait_step(&engine, "LOC-5", STEP_APPROVE, StepStatus::WaitingHuman);
}

#[test]
fn it_a_control_event_saves_its_state_marks_and_journal_lines_in_one_transaction() {
    let harness = Harness::new("flows_one_transaction");
    let engine = harness.engine();
    let database = engine.executor().store().database().unwrap();
    engine
        .start(ticket("LOC-62"), Some("test-flow"), None)
        .unwrap();
    wait_step(&engine, "LOC-62", STEP_DEVELOP, StepStatus::Running);
    wait_until("the engine to go idle", WAIT_LIMIT, || {
        engine.executor().is_idle()
    });
    let lines_before = engine.journal("LOC-62").unwrap().len();
    let writes_before = database.io_counts().1;

    engine.pause("LOC-62", ACTOR).unwrap();

    let journal = engine.journal("LOC-62").unwrap();
    assert_eq!(
        database.io_counts().1 - writes_before,
        2,
        "the transition, then the line naming the actor"
    );
    assert_eq!(journal.len(), lines_before + 2);
    assert!(journal[lines_before].actor.is_none());
    assert_eq!(journal[lines_before + 1].line, format!("pause by {ACTOR}"));
}

#[test]
fn it_a_flow_ended_over_the_retention_keeps_its_row_and_refuses_further_events() {
    let harness = Harness::new("flows_purged_detail");
    harness.clock.advance(-OLD_FLOW_AGE_MS);
    let engine = harness.engine();
    engine
        .start(
            ticket(PURGE_KEY),
            Some(EXECUTION_FLOW),
            settings(false, false, false),
        )
        .unwrap();
    wait_until("the run to end", WAIT_LIMIT, || {
        engine
            .get(PURGE_KEY)
            .is_ok_and(|state| state.status == FlowStatus::Done)
    });
    wait_until("the engine to go idle", WAIT_LIMIT, || {
        engine.executor().is_idle()
    });
    assert!(!engine.journal(PURGE_KEY).unwrap().is_empty());

    engine.purge_old_details();

    let state = engine.get(PURGE_KEY).unwrap();
    assert_eq!(state.status, FlowStatus::Done);
    assert_eq!(state.def.id, EXECUTION_FLOW);
    assert!(state.def.steps.is_empty());
    assert!(!state.steps.is_empty());
    assert!(engine.journal(PURGE_KEY).unwrap().is_empty());
    assert_eq!(engine.list(None, None).len(), 1);
    let manual = ManualRequest::Action {
        name: COUNT_ACTION.to_string(),
        with: BTreeMap::new(),
    };
    for refused in [
        engine.manual(PURGE_KEY, manual, ACTOR).unwrap_err(),
        engine.retry(PURGE_KEY, STEP_PREPARE, ACTOR).unwrap_err(),
        engine.pause(PURGE_KEY, ACTOR).unwrap_err(),
    ] {
        assert!(conflict_of(&refused), "{refused}");
        assert!(refused.to_string().contains("purged"), "{refused}");
    }

    harness.clock.advance(OLD_FLOW_AGE_MS);
    let again = engine
        .start(
            ticket(PURGE_KEY),
            Some(EXECUTION_FLOW),
            settings(false, false, false),
        )
        .unwrap();
    assert_eq!(again.def.steps.len(), 5);
    wait_until("the new run to end", WAIT_LIMIT, || {
        engine
            .get(PURGE_KEY)
            .is_ok_and(|state| state.status == FlowStatus::Done && !state.def.steps.is_empty())
    });
    assert!(!engine.executor().store().detail_purged(PURGE_KEY).unwrap());
}

#[test]
fn it_abort_cancels_the_running_session() {
    let harness = Harness::new("flows_abort");
    let engine = harness.engine();
    engine
        .start(ticket("LOC-6"), Some("test-flow"), None)
        .unwrap();
    wait_until("the session", WAIT_LIMIT, || {
        harness.sessions.launch_count() == 1
    });
    let session = harness.sessions.session_of(0);

    engine.abort("LOC-6", ACTOR).unwrap();
    assert_eq!(run_status(&engine, "LOC-6"), FlowStatus::Aborted);
    assert!(!harness.sessions.is_running(&session));
    assert!(engine
        .start(ticket("LOC-6"), Some("test-flow"), None)
        .is_ok());
}

#[test]
fn it_restart_during_a_human_step_keeps_the_inbox_entry() {
    let harness = Harness::new("flows_restart_human");
    let first = harness.engine();
    first
        .start(
            ticket("LOC-7"),
            Some("test-flow"),
            settings(false, false, true),
        )
        .unwrap();
    wait_step(&first, "LOC-7", STEP_APPROVE, StepStatus::WaitingHuman);
    wait_effect(&first, "LOC-7", "approve:0:create_inbox");
    drop(first);

    let second = harness.engine();
    assert_eq!(resume_all(&second), 1);
    assert_eq!(second.inbox_entries().len(), 1);
    assert_eq!(run_status(&second, "LOC-7"), FlowStatus::WaitingHuman);

    second.approve("LOC-7", STEP_APPROVE, ACTOR).unwrap();
    wait_until("the run to end", WAIT_LIMIT, || {
        run_status(&second, "LOC-7") == FlowStatus::Done
    });
    assert_eq!(harness.runs.load(Ordering::SeqCst), 2);
}

#[test]
fn a_human_step_inbox_item_carries_the_context_of_the_step_before() {
    let harness = Harness::new("flows_inbox_context");
    *harness.sessions.outputs.lock().unwrap() = BTreeMap::from([
        ("verdict".to_string(), json!("done")),
        ("spec_issues".to_string(), json!(["unclear goal"])),
        ("internal".to_string(), json!("hidden")),
    ]);
    let engine = harness.engine();
    engine
        .start(ticket("LOC-40"), Some("test-flow"), None)
        .unwrap();
    wait_until("the session", WAIT_LIMIT, || {
        harness.sessions.launch_count() == 1
    });
    harness
        .sessions
        .finish(&harness.sessions.session_of(0), RUN_DONE);
    resume_all(&engine);
    wait_step(&engine, "LOC-40", STEP_APPROVE, StepStatus::WaitingHuman);
    wait_effect(&engine, "LOC-40", "approve:0:create_inbox");

    let view = engine.view("LOC-40").unwrap();
    assert_eq!(
        view["inbox"][0]["context"],
        json!({"from_step": STEP_DEVELOP, "verdict": "done", "spec_issues": ["unclear goal"]})
    );
}

#[test]
fn it_restart_with_a_session_finished_meanwhile_reads_its_outcome() {
    let harness = Harness::new("flows_restart_finished");
    let first = harness.engine();
    first
        .start(ticket("LOC-8"), Some("test-flow"), None)
        .unwrap();
    wait_effect(&first, "LOC-8", "develop:0:start_pipeline");
    drop(first);

    harness
        .sessions
        .finish(&harness.sessions.session_of(0), RUN_DONE);
    let second = harness.engine();
    resume_all(&second);

    wait_step(&second, "LOC-8", STEP_APPROVE, StepStatus::WaitingHuman);
    assert_eq!(
        step_status(&second, "LOC-8", STEP_DEVELOP),
        Some(StepStatus::Done)
    );
    assert_eq!(harness.sessions.launch_count(), 1);
}

#[test]
fn it_restart_with_a_vanished_session_fails_the_step_as_orphaned_and_retry_relaunches() {
    let harness = Harness::new("flows_restart_vanished");
    let first = harness.engine();
    first
        .start(ticket("LOC-9"), Some("test-flow"), None)
        .unwrap();
    wait_effect(&first, "LOC-9", "develop:0:start_pipeline");
    drop(first);

    harness.sessions.forget(&harness.sessions.session_of(0));
    let second = harness.engine();
    resume_all(&second);

    let state: FlowState = second.get("LOC-9").unwrap();
    assert_eq!(state.status, FlowStatus::Failed);
    let develop = &state.steps[STEP_DEVELOP];
    assert_eq!(develop.status, StepStatus::Failed);
    assert_eq!(
        develop
            .reason
            .as_ref()
            .map(aidp_flows::models::enums::StepReason::as_str),
        Some("orphaned")
    );
    assert_eq!(
        ticket_status_of(&state),
        Some(aidp_tickets::model::Status::Blocked)
    );

    second.retry("LOC-9", STEP_DEVELOP, ACTOR).unwrap();
    wait_until("a second launch", WAIT_LIMIT, || {
        harness.sessions.launch_count() == 2
    });
    assert_eq!(
        step_status(&second, "LOC-9", STEP_DEVELOP),
        Some(StepStatus::Running)
    );
}

#[test]
fn it_retry_of_a_failed_pipeline_step_continues_its_paused_run() {
    let harness = Harness::new("flows_retry_paused_run");
    let engine = harness.engine();
    engine
        .start(ticket("LOC-21"), Some("test-flow"), None)
        .unwrap();
    wait_effect(&engine, "LOC-21", "develop:0:start_pipeline");
    let run = harness.sessions.session_of(0);
    harness.sessions.pause(&run);
    resume_all(&engine);
    wait_step(&engine, "LOC-21", STEP_DEVELOP, StepStatus::Failed);

    engine.retry("LOC-21", STEP_DEVELOP, ACTOR).unwrap();
    wait_effect(&engine, "LOC-21", "develop:1:start_pipeline");
    assert_eq!(harness.sessions.launch_count(), 1);
    assert!(harness.sessions.is_running(&run));

    harness.sessions.finish(&run, RUN_DONE);
    resume_all(&engine);
    wait_step(&engine, "LOC-21", STEP_APPROVE, StepStatus::WaitingHuman);
    assert_eq!(
        step_status(&engine, "LOC-21", STEP_DEVELOP),
        Some(StepStatus::Done)
    );
    assert_eq!(harness.sessions.launch_count(), 1);
}

#[test]
fn it_restart_during_a_wait_resumes_it_without_replaying_done_steps() {
    let harness = Harness::new("flows_restart_wait");
    let first = harness.engine();
    first
        .start(
            ticket("LOC-10"),
            Some("test-flow"),
            settings(false, true, false),
        )
        .unwrap();
    wait_step(&first, "LOC-10", STEP_COOLDOWN, StepStatus::WaitingExternal);
    wait_effect(&first, "LOC-10", "cooldown:0:start_wait");
    assert_eq!(harness.runs.load(Ordering::SeqCst), 1);
    drop(first);

    let second = harness.engine();
    resume_all(&second);
    assert_eq!(
        step_status(&second, "LOC-10", STEP_COOLDOWN),
        Some(StepStatus::WaitingExternal)
    );
    assert_eq!(harness.runs.load(Ordering::SeqCst), 1);

    harness.clock.advance(MINUTE_MS);
    resume_all(&second);
    wait_until("the run to end", WAIT_LIMIT, || {
        run_status(&second, "LOC-10") == FlowStatus::Done
    });
    assert_eq!(harness.runs.load(Ordering::SeqCst), 2);
    assert_eq!(
        step_status(&second, "LOC-10", STEP_PREPARE),
        Some(StepStatus::Done)
    );
}

#[test]
fn it_insufficient_budget_parks_the_pipeline_step_until_it_returns() {
    let harness = Harness::new("flows_budget");
    harness.budget.store(false, Ordering::SeqCst);
    let engine = harness.engine();
    engine
        .start(ticket("LOC-11"), Some("test-flow"), None)
        .unwrap();

    wait_step(&engine, "LOC-11", STEP_DEVELOP, StepStatus::WaitingExternal);
    let state = engine.get("LOC-11").unwrap();
    assert_eq!(
        state.steps[STEP_DEVELOP]
            .reason
            .as_ref()
            .map(aidp_flows::models::enums::StepReason::as_str),
        Some("budget")
    );
    assert_eq!(state.status, FlowStatus::WaitingExternal);
    assert_eq!(harness.sessions.launch_count(), 0);

    harness.budget.store(true, Ordering::SeqCst);
    resume_all(&engine);
    wait_until("the launch", WAIT_LIMIT, || {
        harness.sessions.launch_count() == 1
    });
    assert_eq!(
        step_status(&engine, "LOC-11", STEP_DEVELOP),
        Some(StepStatus::Running)
    );
}

#[test]
fn it_a_paused_run_waiting_for_budget_starts_nothing_until_resume() {
    let harness = Harness::new("flows_budget_pause");
    harness.budget.store(false, Ordering::SeqCst);
    let engine = harness.engine();
    engine
        .start(ticket("LOC-14"), Some("test-flow"), None)
        .unwrap();
    wait_step(&engine, "LOC-14", STEP_DEVELOP, StepStatus::WaitingExternal);
    engine.pause("LOC-14", "alexis").unwrap();

    harness.budget.store(true, Ordering::SeqCst);
    resume_all(&engine);

    assert_eq!(
        step_status(&engine, "LOC-14", STEP_DEVELOP),
        Some(StepStatus::WaitingExternal)
    );
    engine.resume("LOC-14", "alexis").unwrap();
    resume_all(&engine);
    wait_until("the launch", WAIT_LIMIT, || {
        harness.sessions.launch_count() == 1
    });
}

#[test]
fn it_two_tickets_of_one_repo_run_their_pipelines_in_parallel() {
    let harness = Harness::new("flows_parallel");
    let engine = harness.engine();
    engine
        .start(ticket("LOC-12"), Some("test-flow"), None)
        .unwrap();
    engine
        .start(ticket("LOC-13"), Some("test-flow"), None)
        .unwrap();

    wait_until("both sessions", WAIT_LIMIT, || {
        harness.sessions.launch_count() == 2
    });
    assert!(harness.sessions.is_running("s0") && harness.sessions.is_running("s1"));
    let keys = harness.sessions.workspace_keys();
    assert_eq!(keys.len(), 2);
    assert_ne!(keys[0], keys[1]);
}

#[test]
fn it_a_writing_action_waits_for_the_workspace_then_runs() {
    let harness = Harness::new("flows_lock");
    let engine = harness.engine();
    let held = workspace_key(&harness.sessions.vault, REPO, "LOC-14");
    assert!(harness.sessions.lock.try_acquire(&held));

    let flow = single_step_flow(action_step("write-step", WRITE_ACTION));
    engine.start_with_def(ticket("LOC-14"), flow, None).unwrap();
    std::thread::sleep(SHORT_LOCK_WAIT * 4);
    assert_eq!(harness.writes.load(Ordering::SeqCst), 0);
    assert_eq!(
        step_status(&engine, "LOC-14", "write-step"),
        Some(StepStatus::Running)
    );

    harness.sessions.lock.release(&held);
    resume_all(&engine);
    wait_until("the run to end", WAIT_LIMIT, || {
        run_status(&engine, "LOC-14") == FlowStatus::Done
    });
    assert_eq!(harness.writes.load(Ordering::SeqCst), 1);
    assert!(!harness.sessions.lock.is_busy(&held));
}

#[test]
fn it_failing_actions_map_to_failed_escalated_or_a_warning() {
    let harness = Harness::new("flows_fail");
    let engine = harness.engine();
    let fail = |kind: &str| Step {
        use_: Some(BuiltinAction::Fail.as_str().to_string()),
        with: BTreeMap::from([("kind".to_string(), json!(kind))]),
        ..Step::new("boom", StepKind::Action)
    };

    engine
        .start_with_def(ticket("LOC-15"), single_step_flow(fail("technical")), None)
        .unwrap();
    wait_until("failure", WAIT_LIMIT, || {
        run_status(&engine, "LOC-15") == FlowStatus::Failed
    });

    engine
        .start_with_def(ticket("LOC-16"), single_step_flow(fail("business")), None)
        .unwrap();
    wait_until("escalation", WAIT_LIMIT, || {
        run_status(&engine, "LOC-16") == FlowStatus::Escalated
    });

    let mut tolerated = fail("technical");
    tolerated.on_error = aidp_flows::OnError::Warn;
    let flow = FlowDef {
        steps: vec![tolerated, action_step("after", COUNT_ACTION)],
        ..single_step_flow(action_step("unused", COUNT_ACTION))
    };
    engine.start_with_def(ticket("LOC-17"), flow, None).unwrap();
    wait_until("the run to end", WAIT_LIMIT, || {
        run_status(&engine, "LOC-17") == FlowStatus::Done
    });
    assert_eq!(
        engine.get("LOC-17").unwrap().steps["boom"].warnings.len(),
        1
    );
}

#[test]
fn it_manual_action_is_journaled_and_runs_beside_the_flow() {
    let harness = Harness::new("flows_manual");
    let engine = harness.engine();
    engine
        .start(ticket("LOC-18"), Some("test-flow"), None)
        .unwrap();
    wait_step(&engine, "LOC-18", STEP_DEVELOP, StepStatus::Running);

    let request = ManualRequest::Action {
        name: COUNT_ACTION.to_string(),
        with: BTreeMap::new(),
    };
    engine.manual("LOC-18", request, ACTOR).unwrap();
    wait_until("the manual action", WAIT_LIMIT, || {
        engine
            .journal("LOC-18")
            .unwrap()
            .iter()
            .any(|line| line.line.contains("manual effect"))
    });
    assert_eq!(
        step_status(&engine, "LOC-18", STEP_DEVELOP),
        Some(StepStatus::Running)
    );
}

#[test]
fn it_state_is_written_before_effects_and_list_filters_by_status() {
    let harness = Harness::new("flows_store");
    let engine = harness.engine();
    engine
        .start(ticket("LOC-19"), Some("test-flow"), None)
        .unwrap();
    wait_step(&engine, "LOC-19", STEP_DEVELOP, StepStatus::Running);

    let ticket_dir = harness
        .sessions
        .vault
        .join("Pipelines")
        .join(REPO)
        .join("LOC-19");
    wait_until("state and journal rows", WAIT_LIMIT, || {
        let store = engine.executor().store();
        store.load_state(REPO, "LOC-19").is_some()
            && !store.read_journal(REPO, "LOC-19").unwrap().is_empty()
    });
    assert!(!ticket_dir.join("flow/state.json").exists());
    assert!(!ticket_dir.join("flow/journal.jsonl").exists());
    assert!(!ticket_dir.join("_flow.md").exists());

    assert_eq!(engine.list(Some("running"), Some(SERVICE)).len(), 1);
    assert!(engine.list(Some("done"), None).is_empty());
    assert!(engine.list(None, Some("other")).is_empty());

    wait_until("the pipeline effect to be recorded", WAIT_LIMIT, || {
        engine.get("LOC-19").is_ok_and(|state| {
            state
                .effects_applied
                .iter()
                .any(|id| id.ends_with("start_pipeline"))
        })
    });
}

#[test]
fn subprocess_exit_codes_map_to_outcomes() {
    let business = [4];
    assert_eq!(
        classify_exit(5, "", "", &business),
        ActionOutcome::TechnicalError(format!(
            "exit 5: {}",
            aidp_gateway_base::models::constants::flow_execution::EMPTY_ACTION_ERROR
        ))
    );
    assert!(matches!(
        classify_exit(0, "{\"ok\":true}", "", &business),
        ActionOutcome::Ok(outputs) if outputs["ok"] == json!(true)
    ));
    assert!(matches!(
        classify_exit(4, "", "refused", &business),
        ActionOutcome::BusinessError(_)
    ));
    assert!(matches!(
        classify_exit(5, "", "boom", &business),
        ActionOutcome::TechnicalError(_)
    ));
    assert!(matches!(
        classify_exit(0, "plain", "", &business),
        ActionOutcome::Ok(outputs) if outputs["stdout"] == json!("plain")
    ));
}

#[test]
fn subprocess_action_runs_through_the_process_runner() {
    let runner: Arc<dyn ProcessRunner> = Arc::new(
        ScriptedProcessRunner::new()
            .with_output(ScriptedOutput {
                status_code: 0,
                ..ScriptedOutput::default()
            })
            .with_spawn_stdout(b"{\"pr\":42}".to_vec()),
    );
    let action = SubprocessAction::new(["gh", "pr-view"]).holding_workspace();
    let context = ActionContext {
        key: "LOC-20",
        workspace: None,
        runner: runner.as_ref(),
    };
    assert!(action.writes());
    match action.run(&context, &BTreeMap::new()) {
        ActionOutcome::Ok(outputs) => assert_eq!(outputs["pr"], json!(42)),
        other => panic!("unexpected outcome {other:?}"),
    }
}

#[test]
fn session_admission_waits_for_a_held_workspace() {
    let workspace = TempWorkspace::new("flows_admission");
    let state_dir = workspace.child("state");
    let project_dir = workspace.child("project");
    std::fs::create_dir_all(&state_dir).unwrap();
    std::fs::create_dir_all(&project_dir).unwrap();
    let projects = Arc::new(Projects::load(&state_dir));
    let project = projects.add(project_dir.to_str().unwrap());
    let runner: Arc<dyn ProcessRunner> = Arc::new(
        ScriptedProcessRunner::new().with_spawn_stdout(b"{\"type\":\"result\"}\n".to_vec()),
    );
    let manager =
        SessionManager::load_with_runner(&state_dir, Arc::new(Bus::new()), projects, runner);
    let checkout = Workspace {
        kind: WorkspaceKind::Project,
        path: project_dir,
        branch: None,
        name: None,
    }
    .key();

    assert!(manager.try_hold_workspace(&checkout));
    assert!(!manager.try_hold_workspace(&checkout));
    assert!(manager.is_workspace_busy(&checkout));
    let request = StartRequest {
        project_id: project.id,
        engine: Some("prompt".to_string()),
        prompt: Some("hello".to_string()),
        ..StartRequest::default()
    };
    assert!(matches!(manager.start(request).unwrap(), Launch::Queued(_)));

    manager.release_workspace(&checkout);
    wait_until("the queued launch to finish", WAIT_LIMIT, || {
        let done = manager
            .list(None, None, 10)
            .iter()
            .any(|record| record.status == SessionStatus::Done);
        done && !manager.is_workspace_busy(&checkout)
    });
}

#[test]
fn manager_sessions_start_a_flow_origin_session_in_the_ticket_workspace() {
    let _vault_off = EnvGuard::set("AIDP_VAULT", "off");
    let workspace = TempWorkspace::new("flows_manager_sessions");
    let state_dir = workspace.child("state");
    let project_dir = workspace.child("project");
    std::fs::create_dir_all(&state_dir).unwrap();
    std::fs::create_dir_all(&project_dir).unwrap();
    let projects = Arc::new(Projects::load(&state_dir));
    let project = projects.add(project_dir.to_str().unwrap());
    let runner: Arc<dyn ProcessRunner> = Arc::new(
        ScriptedProcessRunner::new().with_spawn_stdout(b"{\"type\":\"result\"}\n".to_vec()),
    );
    let manager = SessionManager::load_with_runner(
        &state_dir,
        Arc::new(Bus::new()),
        projects.clone(),
        runner,
    );
    let native = aidp_gateway_runs::native_runs::NativeRunManager::new(
        aidp_gateway_runs::native_runs::NativeDeps::new(
            manager.clone(),
            projects.clone(),
            Arc::new(Bus::new()),
            Arc::new(aidp_gateway_base::models::budget_guard::AlwaysAllow),
            Arc::new(aidp_gateway_base::models::local_lock::LocalLock::default()),
            &state_dir,
            None,
        ),
    );
    let launcher = Arc::new(aidp_gateway_runs::launcher::RunLauncher::new(
        manager.clone(),
        native,
    ));
    let port = ManagerSessions::new(manager.clone(), projects, launcher);

    let reference = port
        .project_for(&json!({ "key": MANAGER_TICKET_KEY, "service": project.name }))
        .expect("the project of the ticket");
    assert_eq!(reference.id, project.id);
    let inputs_file = workspace.child("inputs.json");
    let launch = PipelineLaunch {
        key: MANAGER_TICKET_KEY.to_string(),
        ticket_key: MANAGER_TICKET_KEY.to_string(),
        provider: None,
        permission_mode: None,
        limits: aidp_gateway_base::models::mcp_launch_limits::McpLaunchLimits::default(),
        step: STEP_DEVELOP.to_string(),
        template: "dev-aidp".to_string(),
        project: reference,
        inputs_file: inputs_file.clone(),
        auto_approve_gates: None,
        autonomous: false,
        headless: false,
        engine: Some(Engine::Workflow),
        effort: None,
        agent_executor: aidp_gateway_base::models::enums::agent_executor::AgentExecutor::Internal,
        project_checkout: false,
        flow: Default::default(),
        flow_mcp: Vec::new(),
    };
    let SessionStart::Started(session_id) = port.start(&launch).unwrap() else {
        panic!("expected a started session");
    };

    let record = manager.get(&session_id).expect("the session record");
    assert_eq!(record.origin.kind, "flow");
    assert_eq!(record.origin.r#ref.as_deref(), Some(MANAGER_TICKET_KEY));
    assert_eq!(record.origin.label.as_deref(), Some(STEP_DEVELOP));
    assert!(record.prompt.contains(inputs_file.to_str().unwrap()));
    wait_until("the session to end", WAIT_LIMIT, || {
        matches!(port.state(&session_id), SessionState::Ended { .. })
    });
    match port.state(&session_id) {
        SessionState::Ended { run_status, .. } => assert_eq!(run_status.as_str(), RUN_DONE),
        other => panic!("unexpected state {other:?}"),
    }
    assert_eq!(port.state("unknown"), SessionState::Gone);
}

/// Starts a `workspace: project` pipeline step of a project that has (or has not) a test checkout
/// and returns the cwd of the session, with the project dir and the clone dir.
fn project_flow_session_cwd(tag: &str, with_test_checkout: bool) -> (String, PathBuf, PathBuf) {
    let _vault_off = EnvGuard::set("AIDP_VAULT", "off");
    let workspace = TempWorkspace::new(tag);
    let state_dir = workspace.child("state");
    let project_dir = workspace.child("project");
    let clone_dir = workspace.child("test-clone");
    for dir in [&state_dir, &project_dir, &clone_dir] {
        std::fs::create_dir_all(dir).unwrap();
    }
    let projects = Arc::new(Projects::load(&state_dir));
    let project = projects.add(project_dir.to_str().unwrap());
    if with_test_checkout {
        projects
            .set_test_checkout(&project.id, clone_dir.to_str())
            .unwrap();
    }
    let runner: Arc<dyn ProcessRunner> = Arc::new(
        ScriptedProcessRunner::new().with_spawn_stdout(
            b"{\"type\":\"result\"}
"
            .to_vec(),
        ),
    );
    let manager = SessionManager::load_with_runner(
        &state_dir,
        Arc::new(Bus::new()),
        projects.clone(),
        runner,
    );
    let native = aidp_gateway_runs::native_runs::NativeRunManager::new(
        aidp_gateway_runs::native_runs::NativeDeps::new(
            manager.clone(),
            projects.clone(),
            Arc::new(Bus::new()),
            Arc::new(aidp_gateway_base::models::budget_guard::AlwaysAllow),
            Arc::new(aidp_gateway_base::models::local_lock::LocalLock::default()),
            &state_dir,
            None,
        ),
    );
    let launcher = Arc::new(aidp_gateway_runs::launcher::RunLauncher::new(
        manager.clone(),
        native,
    ));
    let port = ManagerSessions::new(manager.clone(), projects, launcher);
    let ticket = json!({ "key": MANAGER_TICKET_KEY, "service": project.name });
    assert_eq!(
        port.test_checkout_for(&ticket).is_some(),
        with_test_checkout
    );
    let launch = PipelineLaunch {
        key: MANAGER_TICKET_KEY.to_string(),
        ticket_key: MANAGER_TICKET_KEY.to_string(),
        provider: None,
        permission_mode: None,
        limits: aidp_gateway_base::models::mcp_launch_limits::McpLaunchLimits::default(),
        step: STEP_DEVELOP.to_string(),
        template: "dev-aidp".to_string(),
        project: port.project_for(&ticket).unwrap(),
        inputs_file: workspace.child("inputs.json"),
        auto_approve_gates: None,
        autonomous: false,
        headless: false,
        engine: Some(Engine::Workflow),
        effort: None,
        agent_executor: aidp_gateway_base::models::enums::agent_executor::AgentExecutor::Internal,
        project_checkout: true,
        flow: Default::default(),
        flow_mcp: Vec::new(),
    };
    let SessionStart::Started(session_id) = port.start(&launch).unwrap() else {
        panic!("expected a started session");
    };
    let cwd = manager.get(&session_id).expect("the session record").cwd;
    wait_until("the session to end", WAIT_LIMIT, || {
        matches!(port.state(&session_id), SessionState::Ended { .. })
    });
    (cwd, project_dir, clone_dir)
}

fn same_dir(left: &str, right: &Path) -> bool {
    let norm = |text: &str| text.replace('\\', "/").trim_end_matches('/').to_lowercase();
    norm(left) == norm(&right.to_string_lossy())
}

#[test]
fn project_flow_session_runs_in_the_test_checkout() {
    let (cwd, project_dir, clone_dir) = project_flow_session_cwd("flows_tc_session", true);
    assert!(same_dir(&cwd, &clone_dir), "cwd {cwd}");
    assert!(!same_dir(&cwd, &project_dir));
}

#[test]
fn project_flow_session_falls_back_to_the_project_without_a_test_checkout() {
    let (cwd, project_dir, _) = project_flow_session_cwd("flows_tc_fallback", false);
    assert!(same_dir(&cwd, &project_dir), "cwd {cwd}");
}

#[test]
fn it_probe_outputs_become_the_step_outputs() {
    let harness = Harness::new("flows_probe_outputs");
    let engine = harness.engine_with_probe(Some(ScriptedProbe { immediate: true }));
    let flow = single_step_flow(wait_step_def(STEP_WATCH, SCRIPTED_PROBE));
    engine.start_with_def(ticket("LOC-20"), flow, None).unwrap();
    wait_step(&engine, "LOC-20", STEP_WATCH, StepStatus::Done);
    let state = engine.get("LOC-20").unwrap();
    assert_eq!(
        state.steps[STEP_WATCH].outputs[OUTPUT_CONCLUSION],
        json!(CONCLUSION_SUCCESS)
    );
}

#[test]
fn it_probe_state_round_trips_between_polls() {
    let harness = Harness::new("flows_probe_state");
    let engine = harness.engine_with_probe(Some(ScriptedProbe { immediate: false }));
    let flow = single_step_flow(wait_step_def(STEP_WATCH, SCRIPTED_PROBE));
    engine.start_with_def(ticket("LOC-21"), flow, None).unwrap();
    wait_step(&engine, "LOC-21", STEP_WATCH, StepStatus::WaitingExternal);

    resume_all(&engine);
    wait_step(&engine, "LOC-21", STEP_WATCH, StepStatus::Done);
    let state = engine.get("LOC-21").unwrap();
    assert_eq!(
        state.steps[STEP_WATCH].outputs[OUTPUT_SEEN],
        json!({ STATE_POLLS: 1 })
    );
}

/// Runs a writing step carrying one input, returns the holder seen during it and the one left after.
fn holder_around_step(
    tag: &str,
    input: &str,
    value: Value,
    number: u64,
) -> (Option<PrWorkspaceHolder>, Option<PrWorkspaceHolder>) {
    let harness = Harness::new(tag);
    let seen = Arc::new(Mutex::new(None));
    let mut engine_registry = Registry::with_builtins();
    engine_registry.register_action(
        HOLDER_ACTION,
        Arc::new(HolderProbeAction {
            vault: harness.sessions.vault.clone(),
            number,
            seen: seen.clone(),
        }),
    );
    let ports = Ports {
        sessions: harness.sessions.clone(),
        budget: Arc::new(Switch(harness.budget.clone(), harness.ceiling.clone())),
        lock: harness.sessions.lock.clone(),
        bus: harness.bus.clone(),
        clock: harness.clock.clone(),
        ids: Arc::new(CountingIds(AtomicUsize::new(0))),
        runner: Arc::new(ScriptedProcessRunner::new()),
        lock_wait: SHORT_LOCK_WAIT,
    };
    let engine = FlowEngine::new(
        harness.sessions.vault.clone(),
        harness.workspace.child("state"),
        engine_registry,
        ports,
        FlowEngineConfig::default(),
    );
    let step = Step {
        use_: Some(HOLDER_ACTION.to_string()),
        with: BTreeMap::from([(input.to_string(), value)]),
        ..Step::new(STEP_HOLDER, StepKind::Action)
    };
    engine
        .start_with_def(ticket("LOC-90"), single_step_flow(step), None)
        .unwrap();
    wait_until("the run to end", WAIT_LIMIT, || {
        run_status(&engine, "LOC-90") == FlowStatus::Done
    });
    let after = pr_workspace_holder::read(&harness.sessions.vault, REPO, number);
    let during = seen.lock().unwrap().clone();
    (during, after)
}

/// A string pull request input records the holder and the file goes away with the guard.
#[test]
fn record_holder_writes_for_a_string_input_and_removes_it_on_drop() {
    let (during, after) = holder_around_step(
        "flows_holder_text",
        INPUT_PR_TEXT,
        json!(PR_AS_TEXT),
        PR_AS_TEXT_NUMBER,
    );

    assert_eq!(
        during.map(|holder| holder.stage),
        Some(HOLDER_ACTION.to_string())
    );
    assert_eq!(after, None);
}

/// A numeric pull request input records the holder and the file goes away with the guard.
#[test]
fn record_holder_writes_for_a_numeric_input_and_removes_it_on_drop() {
    let (during, after) = holder_around_step(
        "flows_holder_number",
        INPUT_PR_NUMBER_VALUE,
        json!(PR_AS_NUMBER),
        PR_AS_NUMBER,
    );

    assert_eq!(
        during.map(|holder| holder.stage),
        Some(HOLDER_ACTION.to_string())
    );
    assert_eq!(after, None);
}

/// A busy manual launch writes its refusal and leaves no phantom running session.
#[test]
fn manual_busy_launch_records_the_workspace_refusal() {
    let harness = Harness::new(EXECUTION_KEY);
    let engine = harness.engine();
    let executor = engine.executor();
    let mut state = FlowState::new(EXECUTION_KEY, FlowDef::default());
    state.ticket = ticket(BUSINESS_TICKET_KEY);
    state.status = FlowStatus::Paused;
    state.started_at = Some(executor.now());
    executor
        .store
        .save_state(REPO, &state, &executor.now())
        .unwrap();
    let workspace = workspace_key(&harness.sessions.vault, REPO, EXECUTION_KEY);
    assert!(harness.sessions.lock.try_acquire(&workspace));
    executor
        .start_pipeline(
            REPO,
            &state,
            crate::models::StepLaunch {
                effect: &aidp_flows::machine::effect_id(
                    MANUAL_LABEL,
                    0,
                    aidp_flows::EffectName::StartPipeline.as_str(),
                ),
                step: MANUAL_LABEL,
                template: PIPELINE_TEMPLATE,
                with: &BTreeMap::new(),
                effort: None,
            },
        )
        .unwrap();
    assert_eq!(harness.sessions.launch_count(), 0);
    assert!(executor
        .store
        .load_runtime(REPO, EXECUTION_KEY)
        .sessions
        .is_empty());
    let journal = engine.journal(EXECUTION_KEY).unwrap();
    assert_eq!(
        journal
            .iter()
            .filter(|line| line.line == MANUAL_BUSY_LINE)
            .count(),
        1
    );
    harness.sessions.lock.release(&workspace);
}

/// Retrying a rejected human gate creates a distinct unresolved inbox entry.
#[test]
fn rejected_gate_retry_creates_a_fresh_inbox_entry() {
    let harness = Harness::new(EXECUTION_KEY);
    let engine = harness.engine();
    let mut gate = Step::new(DEPLOY_APPROVAL_GATE, StepKind::Human);
    gate.choices = vec![
        aidp_flows::HumanDecision::Approve.as_str().to_string(),
        aidp_flows::HumanDecision::Reject.as_str().to_string(),
    ];
    engine
        .start_with_def(ticket(EXECUTION_KEY), single_step_flow(gate), None)
        .unwrap();
    engine
        .reject(EXECUTION_KEY, DEPLOY_APPROVAL_GATE, ACTOR)
        .unwrap();
    let rejected = engine.executor().store.load_runtime(REPO, EXECUTION_KEY);
    assert_eq!(rejected.inbox.len(), 1);
    assert!(rejected.inbox[0].resolved_at.is_some());
    engine
        .retry(EXECUTION_KEY, DEPLOY_APPROVAL_GATE, ACTOR)
        .unwrap();
    let retried = engine.executor().store.load_runtime(REPO, EXECUTION_KEY);
    assert_eq!(retried.inbox.len(), 2);
    assert_ne!(retried.inbox[0].id, retried.inbox[1].id);
    assert_eq!(retried.inbox[1].iteration, 1);
    assert!(retried.inbox[1].resolved_at.is_none());
    assert_eq!(harness.sessions.launch_count(), 0);
}

fn first_launch_agent_executor(
    tag: &str,
    policy: aidp_gateway_base::models::flow_execution_policy::FlowExecutionPolicy,
) -> aidp_gateway_base::models::enums::agent_executor::AgentExecutor {
    let harness = Harness::new(tag);
    let engine = harness.engine();
    let step = Step {
        use_: Some(PIPELINE_TEMPLATE.to_string()),
        ..Step::new(STEP_DEVELOP, StepKind::Pipeline)
    };
    let request = aidp_gateway_base::models::ticket_flow_request::TicketFlowRequest {
        ticket: ticket(BUSINESS_TICKET_KEY),
        policy: Some(policy),
        ..Default::default()
    };
    engine
        .start_request_with_def(request, single_step_flow(step))
        .unwrap();
    wait_until("the session", WAIT_LIMIT, || {
        harness.sessions.launch_count() == 1
    });
    let executor = harness.sessions.launches.lock().unwrap()[0].agent_executor;
    engine.abort(BUSINESS_TICKET_KEY, ACTOR).unwrap();
    executor
}

#[test]
fn an_external_agents_policy_launches_the_pipeline_with_external_agents() {
    use aidp_gateway_base::models::enums::agent_executor::AgentExecutor;
    use aidp_gateway_base::models::enums::flow_executor_mode::FlowExecutorMode;
    use aidp_gateway_base::models::flow_execution_policy::FlowExecutionPolicy;
    let external = FlowExecutionPolicy {
        executor: FlowExecutorMode::External,
        external_agents: true,
        ..Default::default()
    };
    assert_eq!(
        first_launch_agent_executor("agents_external_launch", external),
        AgentExecutor::External
    );
    assert_eq!(
        first_launch_agent_executor("agents_internal_launch", FlowExecutionPolicy::default()),
        AgentExecutor::Internal
    );
}

#[test]
fn external_agents_without_the_external_executor_refuse_to_start() {
    let harness = Harness::new("agents_need_executor");
    let engine = harness.engine();
    let mut request = execution_request(false, true);
    request.policy.as_mut().unwrap().external_agents = true;

    let error = engine.start_request(request).unwrap_err();

    assert!(error.to_string().contains("externalAgents"), "{error}");
}

#[path = "unity_lock_flow_tests.rs"]
mod unity_lock_flow;

#[test]
fn it_a_ticket_past_its_ceiling_asks_to_continue_and_approval_starts_the_step() {
    let harness = Harness::new("flows_ticket_ceiling");
    harness.ceiling.hit.store(true, Ordering::SeqCst);
    let engine = harness.engine();
    engine
        .start(ticket("LOC-15"), Some("test-flow"), None)
        .unwrap();

    wait_step(&engine, "LOC-15", STEP_DEVELOP, StepStatus::WaitingHuman);
    let state = engine.get("LOC-15").unwrap();
    assert_eq!(
        state.steps[STEP_DEVELOP]
            .reason
            .as_ref()
            .map(aidp_flows::models::enums::StepReason::as_str),
        Some("ticket-budget")
    );
    assert_eq!(harness.sessions.launch_count(), 0);
    resume_all(&engine);
    wait_until("the inbox entry", WAIT_LIMIT, || {
        engine.inbox_entries().len() == 1
    });

    engine.approve("LOC-15", STEP_DEVELOP, ACTOR).unwrap();

    assert_eq!(harness.ceiling.raised.load(Ordering::SeqCst), 1);
    wait_until("the launch", WAIT_LIMIT, || {
        harness.sessions.launch_count() == 1
    });
}

#[test]
fn it_an_approval_refused_on_a_paused_run_leaves_the_ceiling_as_it_was() {
    let harness = Harness::new("flows_ticket_ceiling_paused");
    harness.ceiling.hit.store(true, Ordering::SeqCst);
    let engine = harness.engine();
    engine
        .start(ticket("LOC-17"), Some("test-flow"), None)
        .unwrap();
    wait_step(&engine, "LOC-17", STEP_DEVELOP, StepStatus::WaitingHuman);
    engine.pause("LOC-17", ACTOR).unwrap();

    assert!(engine.approve("LOC-17", STEP_DEVELOP, ACTOR).is_err());
    assert_eq!(harness.ceiling.raised.load(Ordering::SeqCst), 0);

    engine.resume("LOC-17", ACTOR).unwrap();
    engine.approve("LOC-17", STEP_DEVELOP, ACTOR).unwrap();
    assert_eq!(harness.ceiling.raised.load(Ordering::SeqCst), 1);
}

#[test]
fn it_rejecting_the_ceiling_escalates_the_run() {
    let harness = Harness::new("flows_ticket_ceiling_reject");
    harness.ceiling.hit.store(true, Ordering::SeqCst);
    let engine = harness.engine();
    engine
        .start(ticket("LOC-16"), Some("test-flow"), None)
        .unwrap();
    wait_step(&engine, "LOC-16", STEP_DEVELOP, StepStatus::WaitingHuman);

    engine.reject("LOC-16", STEP_DEVELOP, ACTOR).unwrap();

    assert_eq!(run_status(&engine, "LOC-16"), FlowStatus::Escalated);
    assert_eq!(harness.ceiling.raised.load(Ordering::SeqCst), 0);
    assert_eq!(harness.sessions.launch_count(), 0);
}

#[test]
fn it_a_failed_action_reports_a_truncated_stderr_not_the_generic_message() {
    let long = "x".repeat(5000);
    let ActionOutcome::TechnicalError(message) = classify_exit(1, "", &long, &[]) else {
        panic!("technical error expected");
    };
    assert!(message.starts_with("exit 1: xxx"), "{message}");
    assert!(message.len() < 2100, "{}", message.len());
    let ActionOutcome::TechnicalError(message) =
        classify_exit(1, "", "fatal: Unable to create index.lock", &[])
    else {
        panic!("technical error expected");
    };
    assert_eq!(message, "exit 1: fatal: Unable to create index.lock");
}

fn run_with_merge_outputs(merged: bool, conflict: bool) -> FlowState {
    let mut state = FlowState::new(MERGE_TICKET, FlowDef::default());
    let merge = aidp_flows::StepState {
        status: StepStatus::Done,
        outputs: BTreeMap::from([
            (MERGE_OUTPUT_MERGED.to_string(), json!(merged)),
            (MERGE_OUTPUT_CONFLICT.to_string(), json!(conflict)),
        ]),
        ..aidp_flows::StepState::default()
    };
    state.steps.insert(STEP_MERGE_ID.to_string(), merge);
    state
}

/// A merge step ended on a base conflict does not make the ticket done: the flow resolves it.
#[test]
fn a_merge_step_ended_on_a_conflict_keeps_the_ticket_open() {
    assert_eq!(
        ticket_status_of(&run_with_merge_outputs(false, true)),
        Some(aidp_tickets::model::Status::InProgress)
    );
    assert_eq!(
        ticket_status_of(&run_with_merge_outputs(true, false)),
        Some(aidp_tickets::model::Status::Done)
    );
}

/// A merge that ended on a conflict, or that was not confirmed, is not a merged ticket.
#[test]
fn a_merge_step_that_reports_nothing_merged_keeps_the_ticket_open() {
    let mut state = run_with_merge_outputs(false, false);
    state.steps.get_mut(STEP_MERGE_ID).unwrap().status = StepStatus::Done;
    assert_eq!(
        ticket_status_of(&state),
        Some(aidp_tickets::model::Status::InProgress)
    );
}

const STEP_CHECKS_ID: &str = "checks";
const STEP_READY_ID: &str = "ready";
const CHECKS_OUTPUT_PASSED: &str = "passed";

fn ready_run(checks: Option<(StepStatus, Option<bool>)>, defined: bool) -> FlowState {
    let mut def = FlowDef::default();
    if defined {
        def.steps.push(aidp_flows::Step::new(
            STEP_CHECKS_ID,
            aidp_flows::StepKind::default(),
        ));
    }
    let mut state = FlowState::new(MERGE_TICKET, def);
    state.steps.insert(
        STEP_READY_ID.to_string(),
        aidp_flows::StepState {
            status: StepStatus::Done,
            ..aidp_flows::StepState::default()
        },
    );
    if let Some((status, passed)) = checks {
        let outputs = passed
            .map(|value| BTreeMap::from([(CHECKS_OUTPUT_PASSED.to_string(), json!(value))]))
            .unwrap_or_default();
        state.steps.insert(
            STEP_CHECKS_ID.to_string(),
            aidp_flows::StepState {
                status,
                outputs,
                ..aidp_flows::StepState::default()
            },
        );
    }
    state
}

#[test]
fn a_ready_flow_without_a_checks_step_is_in_review() {
    assert_eq!(
        ticket_status_of(&ready_run(None, false)),
        Some(aidp_tickets::model::Status::InReview)
    );
}

#[test]
fn a_ready_flow_whose_checks_have_not_passed_stays_in_progress() {
    for checks in [
        None,
        Some((StepStatus::Running, None)),
        Some((StepStatus::Done, Some(false))),
        Some((StepStatus::Done, None)),
    ] {
        assert_eq!(
            ticket_status_of(&ready_run(checks, true)),
            Some(aidp_tickets::model::Status::InProgress)
        );
    }
}

#[test]
fn a_ready_flow_with_passed_checks_is_in_review() {
    assert_eq!(
        ticket_status_of(&ready_run(Some((StepStatus::Done, Some(true))), true)),
        Some(aidp_tickets::model::Status::InReview)
    );
}

const LOOP_ID: &str = "verify_loop";

#[test]
fn checks_nested_in_a_loop_hold_the_ticket_in_progress_until_they_pass() {
    let mut looped = aidp_flows::Step::new(LOOP_ID, aidp_flows::StepKind::Loop);
    looped.body.push(aidp_flows::Step::new(
        STEP_CHECKS_ID,
        aidp_flows::StepKind::default(),
    ));
    let mut def = FlowDef::default();
    def.steps.push(looped);
    let mut state = FlowState::new(MERGE_TICKET, def);
    state.steps.insert(
        STEP_READY_ID.to_string(),
        aidp_flows::StepState {
            status: StepStatus::Done,
            ..aidp_flows::StepState::default()
        },
    );
    assert_eq!(
        ticket_status_of(&state),
        Some(aidp_tickets::model::Status::InProgress)
    );
    state.steps.insert(
        STEP_CHECKS_ID.to_string(),
        aidp_flows::StepState {
            status: StepStatus::Done,
            outputs: BTreeMap::from([(CHECKS_OUTPUT_PASSED.to_string(), json!(true))]),
            ..aidp_flows::StepState::default()
        },
    );
    assert_eq!(
        ticket_status_of(&state),
        Some(aidp_tickets::model::Status::InReview)
    );
}

fn merge_job(key: &str, effect_id: &str) -> crate::models::ActionJob {
    crate::models::ActionJob {
        key: key.to_string(),
        repo: REPO.to_string(),
        effect_id: effect_id.to_string(),
        name: aidp_flows::models::constants::merge::MERGE_ACTION.to_string(),
        with: BTreeMap::new(),
    }
}

#[test]
fn it_a_merge_is_refused_until_a_human_step_of_the_run_is_approved() {
    let harness = Harness::new("flows_merge_guard");
    let engine = harness.engine();
    engine
        .start(ticket("LOC-80"), Some("human-merge"), None)
        .unwrap();
    wait_until("the approval gate", WAIT_LIMIT, || {
        step_status(&engine, "LOC-80", STEP_APPROVE) == Some(StepStatus::WaitingHuman)
    });
    let job = merge_job("LOC-80", "merge:0:run_action");

    let refused = engine.executor().merge_refusal(&job);

    let Some(ActionOutcome::BusinessError(message)) = refused else {
        panic!("a refusal was expected, got {refused:?}");
    };
    assert_eq!(
        message,
        aidp_gateway_base::models::constants::flow_actions::MERGE_NOT_APPROVED_MESSAGE
    );
    engine.approve("LOC-80", STEP_APPROVE, ACTOR).unwrap();
    assert!(engine.executor().merge_refusal(&job).is_none());
}

#[test]
fn it_a_merge_into_a_parent_branch_needs_no_approval_but_one_into_main_does() {
    let harness = Harness::new("flows_merge_guard_base");
    let engine = harness.engine();
    let bug = json!({
        "key": "LOC-83", "service": SERVICE, "source": "github",
        "github": { "base_branch": "feat/GH-5" },
    });
    let main_bug = json!({
        "key": "LOC-84", "service": SERVICE, "source": "github",
        "github": { "base_branch": "main" },
    });
    engine.start(bug, Some("human-merge"), None).unwrap();
    engine.start(main_bug, Some("human-merge"), None).unwrap();
    wait_until("the approval gates", WAIT_LIMIT, || {
        step_status(&engine, "LOC-83", STEP_APPROVE) == Some(StepStatus::WaitingHuman)
            && step_status(&engine, "LOC-84", STEP_APPROVE) == Some(StepStatus::WaitingHuman)
    });

    assert!(engine
        .executor()
        .merge_refusal(&merge_job("LOC-83", "merge:0:run_action"))
        .is_none());
    assert!(engine
        .executor()
        .merge_refusal(&merge_job("LOC-84", "merge:0:run_action"))
        .is_some());
}

/// Answers `approvals.check` with a fixed decision on a fixed commit.
struct ScriptedPolicy {
    auto_merge: bool,
}

impl FlowAction for ScriptedPolicy {
    fn run(&self, _context: &ActionContext<'_>, _with: &BTreeMap<String, Value>) -> ActionOutcome {
        ActionOutcome::Ok(BTreeMap::from([
            (POLICY_AUTO_MERGE.to_string(), json!(self.auto_merge)),
            (POLICY_HEAD_SHA.to_string(), json!(POLICY_SHA)),
        ]))
    }
}

const POLICY_FLOW: &str = "policy-merge";
const POLICY_AUTO_MERGE: &str = "auto_merge";
const POLICY_HEAD_SHA: &str = "head_sha";
const POLICY_SHA: &str = "abc123";
const STALE_SHA: &str = "moved999";
const SHA_PLACEHOLDER: &str = "sha";

fn policy_harness(tag: &str, key: &str, auto_merge: bool) -> (Harness, crate::models::ActionJob) {
    let harness = Harness::new(tag);
    *harness.policy.lock().unwrap() = Some(Arc::new(ScriptedPolicy { auto_merge }));
    let mut job = merge_job(key, "merge:0:run_action");
    job.with
        .insert(SHA_PLACEHOLDER.to_string(), json!(STALE_SHA));
    (harness, job)
}

#[test]
fn it_a_merge_the_policy_allows_is_authorized_and_pinned_to_the_commit_it_read() {
    let (harness, job) = policy_harness("flows_merge_policy", "LOC-85", true);
    let engine = harness.engine();
    engine
        .start(ticket("LOC-85"), Some(POLICY_FLOW), None)
        .unwrap();
    wait_until("the gate after the policy", WAIT_LIMIT, || {
        step_status(&engine, "LOC-85", STEP_APPROVE) == Some(StepStatus::WaitingHuman)
    });

    assert!(engine.executor().merge_refusal(&job).is_none());
    let with = engine
        .executor()
        .with_facts(&job, vec![SHA_PLACEHOLDER.to_string()], false);
    assert_eq!(with.get(SHA_PLACEHOLDER), Some(&json!(POLICY_SHA)));

    engine.approve("LOC-85", STEP_APPROVE, ACTOR).unwrap();
    let with = engine
        .executor()
        .with_facts(&job, vec![SHA_PLACEHOLDER.to_string()], false);
    assert_eq!(with.get(SHA_PLACEHOLDER), Some(&json!(STALE_SHA)));
}

fn ignore_checks_of(
    engine: &FlowEngine,
    job: &crate::models::ActionJob,
) -> Option<serde_json::Value> {
    engine
        .executor()
        .with_facts(job, vec![SHA_PLACEHOLDER.to_string()], false)
        .get(aidp_gateway_base::models::constants::flow_actions::WITH_IGNORE_CHECKS)
        .cloned()
}

#[test]
fn it_a_merge_ignores_checks_after_a_human_approval_but_not_on_the_policy_alone() {
    let (harness, job) = policy_harness("flows_merge_ignore_checks", "LOC-87", true);
    let engine = harness.engine();
    engine
        .start(ticket("LOC-87"), Some(POLICY_FLOW), None)
        .unwrap();
    wait_until("the gate after the policy", WAIT_LIMIT, || {
        step_status(&engine, "LOC-87", STEP_APPROVE) == Some(StepStatus::WaitingHuman)
    });
    assert_eq!(ignore_checks_of(&engine, &job), None);

    engine.approve("LOC-87", STEP_APPROVE, ACTOR).unwrap();
    assert_eq!(ignore_checks_of(&engine, &job), Some(json!(true)));
}

#[test]
fn it_a_merge_asked_by_hand_ignores_checks_and_a_flow_cannot_set_it() {
    let harness = Harness::new("flows_merge_ignore_manual");
    let engine = harness.engine();
    engine
        .start(ticket("LOC-88"), Some("human-merge"), None)
        .unwrap();
    wait_until("the approval gate", WAIT_LIMIT, || {
        step_status(&engine, "LOC-88", STEP_APPROVE) == Some(StepStatus::WaitingHuman)
    });

    let manual = merge_job("LOC-88", "manual-0:0:run_action");
    assert_eq!(ignore_checks_of(&engine, &manual), Some(json!(true)));

    let mut forged = merge_job("LOC-88", "merge:0:run_action");
    forged.with.insert(
        aidp_gateway_base::models::constants::flow_actions::WITH_IGNORE_CHECKS.to_string(),
        json!(true),
    );
    assert_eq!(ignore_checks_of(&engine, &forged), None);
}

#[test]
fn it_a_merge_the_policy_does_not_allow_still_needs_a_human() {
    let (harness, job) = policy_harness("flows_merge_policy_no", "LOC-86", false);
    let engine = harness.engine();
    engine
        .start(ticket("LOC-86"), Some(POLICY_FLOW), None)
        .unwrap();
    wait_until("the gate after the policy", WAIT_LIMIT, || {
        step_status(&engine, "LOC-86", STEP_APPROVE) == Some(StepStatus::WaitingHuman)
    });

    assert!(engine.executor().merge_refusal(&job).is_some());
    engine.approve("LOC-86", STEP_APPROVE, ACTOR).unwrap();
    assert!(engine.executor().merge_refusal(&job).is_none());
}

#[test]
fn it_a_merge_asked_by_hand_is_not_held_back_by_the_guard() {
    let harness = Harness::new("flows_merge_guard_manual");
    let engine = harness.engine();
    engine
        .start(ticket("LOC-81"), Some("human-merge"), None)
        .unwrap();
    wait_until("the approval gate", WAIT_LIMIT, || {
        step_status(&engine, "LOC-81", STEP_APPROVE) == Some(StepStatus::WaitingHuman)
    });

    let refused = engine
        .executor()
        .merge_refusal(&merge_job("LOC-81", "manual-0:0:run_action"));

    assert!(refused.is_none());
}

#[test]
fn it_a_flow_without_any_human_step_fails_its_merge_step_and_merges_nothing() {
    let harness = Harness::new("flows_merge_unapproved");
    let engine = harness.engine();
    engine
        .start(ticket("LOC-82"), Some("merge-unapproved"), None)
        .unwrap();

    wait_until("the refused merge", WAIT_LIMIT, || {
        step_status(&engine, "LOC-82", STEP_MERGE_ID) == Some(StepStatus::Escalated)
    });

    let state = engine.get("LOC-82").unwrap();
    let merge = &state.steps[STEP_MERGE_ID];
    assert_eq!(merge.status, StepStatus::Escalated);
    assert_eq!(
        merge.detail.as_deref(),
        Some(aidp_gateway_base::models::constants::flow_actions::MERGE_NOT_APPROVED_MESSAGE)
    );
    assert_ne!(state.status, FlowStatus::Done);
}

#[test]
fn it_a_busy_workspace_is_journaled_once_not_at_every_retry() {
    let harness = Harness::new("flows_busy_journal");
    let held = workspace_key(&harness.sessions.vault, REPO, "LOC-30");
    assert!(harness.sessions.lock.try_acquire(&held));
    let engine = harness.engine();
    engine
        .start(ticket("LOC-30"), Some("test-flow"), None)
        .unwrap();
    for _ in 0..3 {
        resume_all(&engine);
    }
    let waiting = |engine: &FlowEngine| {
        engine
            .journal("LOC-30")
            .unwrap()
            .iter()
            .filter(|line| line.line.contains("waiting to start: workspace busy"))
            .count()
    };
    wait_until("the busy line", WAIT_LIMIT, || waiting(&engine) >= 1);
    for _ in 0..3 {
        resume_all(&engine);
    }
    assert_eq!(waiting(&engine), 1);
    assert_eq!(harness.sessions.launch_count(), 0);
}

#[test]
fn it_a_worktree_flow_pipeline_denies_the_unity_mcp() {
    let harness = Harness::new("flows_deny_unity_mcp");
    let engine = harness.engine();
    engine
        .start(ticket("LOC-31"), Some("test-flow"), None)
        .unwrap();
    wait_until("the session", WAIT_LIMIT, || {
        harness.sessions.launch_count() == 1
    });
    let launches = harness.sessions.launches.lock().unwrap();
    assert!(!launches[0].project_checkout);
    assert_eq!(
        launches[0].limits.denied_mcp_tools.get("unity-mcp"),
        Some(&vec!["*".to_string()])
    );
}

/// A `git.restore` that fails `failures` times, then works.
struct FlakyRestore {
    failures: AtomicUsize,
    runs: AtomicUsize,
}

impl FlowAction for FlakyRestore {
    fn writes(&self) -> bool {
        false
    }

    fn run(&self, _context: &ActionContext<'_>, _with: &BTreeMap<String, Value>) -> ActionOutcome {
        self.runs.fetch_add(1, Ordering::SeqCst);
        let left = self.failures.load(Ordering::SeqCst);
        if left > 0 {
            self.failures.store(left - 1, Ordering::SeqCst);
            return ActionOutcome::TechnicalError("git restore failed".to_string());
        }
        ActionOutcome::Ok(BTreeMap::new())
    }
}

#[test]
fn it_a_failed_end_restore_is_journaled_once_held_in_the_test_lane_and_retried() {
    let harness = Harness::new("flows_restore_retry");
    let restore = Arc::new(FlakyRestore {
        failures: AtomicUsize::new(2),
        runs: AtomicUsize::new(0),
    });
    *harness.restore.lock().unwrap() = Some(restore.clone());
    let engine = harness.engine();
    let flow = FlowDef {
        id: "inline".to_string(),
        version: 1,
        workspace: Some(aidp_flows::models::enums::WorkspaceMode::Project),
        steps: vec![
            action_step("count", COUNT_ACTION),
            Step::new("gate", StepKind::Human),
        ],
        ..FlowDef::default()
    };
    engine.start_with_def(ticket("LOC-32"), flow, None).unwrap();
    wait_step(&engine, "LOC-32", "gate", StepStatus::WaitingHuman);
    assert_eq!(engine.lane_load().1.values().sum::<usize>(), 1);

    engine.abort("LOC-32", ACTOR).unwrap();
    wait_until("the failed restore", WAIT_LIMIT, || {
        !engine.executor().failed_restores().is_empty()
    });
    let failures = |engine: &FlowEngine| {
        engine
            .journal("LOC-32")
            .unwrap()
            .iter()
            .filter(|line| line.line.contains("git.restore failed"))
            .count()
    };
    wait_until("the failure line", WAIT_LIMIT, || failures(&engine) == 1);
    assert_eq!(failures(&engine), 1);
    // The ended run still occupies the test checkout.
    assert_eq!(engine.lane_load().1.values().sum::<usize>(), 1);

    wait_until("the restore to work", WAIT_LIMIT, || {
        engine.retry_failed_restores();
        engine.executor().failed_restores().is_empty()
    });
    assert_eq!(restore.runs.load(Ordering::SeqCst), 3);
    assert_eq!(failures(&engine), 1, "journaled once");
    assert_eq!(engine.lane_load().1.values().sum::<usize>(), 0);
}

#[test]
fn it_an_aborted_run_forgets_its_start_wait_reason() {
    let harness = Harness::new("flows_busy_forget");
    let held = workspace_key(&harness.sessions.vault, REPO, "LOC-33");
    assert!(harness.sessions.lock.try_acquire(&held));
    let engine = harness.engine();
    engine
        .start(ticket("LOC-33"), Some("test-flow"), None)
        .unwrap();
    resume_all(&engine);
    wait_until("the busy line", WAIT_LIMIT, || {
        engine
            .journal("LOC-33")
            .unwrap()
            .iter()
            .any(|line| line.line.contains("waiting to start"))
    });
    engine.abort("LOC-33", ACTOR).unwrap();
    assert!(!engine.executor().has_start_wait("LOC-33"));
}

/// A `git.restore` that takes a while.
struct SlowRestore(AtomicUsize);

impl FlowAction for SlowRestore {
    fn writes(&self) -> bool {
        false
    }

    fn run(&self, _context: &ActionContext<'_>, _with: &BTreeMap<String, Value>) -> ActionOutcome {
        self.0.fetch_add(1, Ordering::SeqCst);
        std::thread::sleep(Duration::from_millis(600));
        ActionOutcome::TechnicalError("slow failure".to_string())
    }
}

#[test]
fn it_a_slow_restore_is_not_respawned_by_every_retry() {
    let harness = Harness::new("flows_restore_inflight");
    let slow = Arc::new(SlowRestore(AtomicUsize::new(0)));
    *harness.restore.lock().unwrap() = Some(slow.clone());
    let engine = harness.engine();
    let flow = FlowDef {
        id: "inline".to_string(),
        version: 1,
        workspace: Some(aidp_flows::models::enums::WorkspaceMode::Project),
        steps: vec![
            action_step("count", COUNT_ACTION),
            Step::new("gate", StepKind::Human),
        ],
        ..FlowDef::default()
    };
    engine.start_with_def(ticket("LOC-34"), flow, None).unwrap();
    wait_step(&engine, "LOC-34", "gate", StepStatus::WaitingHuman);
    engine.abort("LOC-34", ACTOR).unwrap();
    wait_until("the first failure", WAIT_LIMIT, || {
        !engine.executor().failed_restores().is_empty()
    });
    wait_until("the retry to start", WAIT_LIMIT, || {
        engine.retry_failed_restores();
        slow.0.load(Ordering::SeqCst) == 2
    });
    for _ in 0..5 {
        engine.retry_failed_restores();
    }
    assert_eq!(slow.0.load(Ordering::SeqCst), 2);
}

const QUESTION_SESSION: &str = "stage-session";
const QUESTION_TEXT: &str = "Which engine? [A / B]";

fn step_reason(engine: &FlowEngine, key: &str, step: &str) -> Option<String> {
    engine
        .get(key)
        .ok()?
        .steps
        .get(step)?
        .reason
        .clone()
        .map(String::from)
}

#[test]
fn an_agent_question_marks_the_step_and_fills_the_inbox_until_it_is_answered() {
    let harness = Harness::new("flows_agent_question");
    let engine = harness.engine();
    engine
        .start(ticket("LOC-30"), Some("test-flow"), None)
        .unwrap();
    wait_until("the session", WAIT_LIMIT, || {
        harness.sessions.launch_count() == 1
    });
    let session = harness.sessions.session_of(0);

    *harness.sessions.question.lock().unwrap() = Some(PendingAgentQuestion {
        session_id: QUESTION_SESSION.to_string(),
        tool_use_id: "tool-1".to_string(),
        summary: QUESTION_TEXT.to_string(),
    });
    resume_all(&engine);
    wait_until("the question", WAIT_LIMIT, || {
        step_reason(&engine, "LOC-30", STEP_DEVELOP).as_deref() == Some("agent-question")
    });

    assert_eq!(
        step_status(&engine, "LOC-30", STEP_DEVELOP),
        Some(StepStatus::Running)
    );
    assert_eq!(run_status(&engine, "LOC-30"), FlowStatus::Running);
    assert!(harness.sessions.is_running(&session));
    assert_eq!(harness.sessions.launch_count(), 1);
    let inbox = engine.inbox_entries();
    assert_eq!(inbox.len(), 1);
    assert_eq!(
        inbox[0].kind,
        aidp_gateway_base::models::enums::inbox_kind::InboxKind::Gate
    );
    assert_eq!(
        inbox[0].action,
        aidp_gateway_base::models::enums::inbox_action::InboxAction::Reply
    );
    assert_eq!(inbox[0].session_id.as_deref(), Some(QUESTION_SESSION));
    assert!(engine.view("LOC-30").unwrap()["inbox"][0]
        .get("context")
        .is_none());
    assert_eq!(inbox[0].title, QUESTION_TEXT);
    assert_eq!(inbox[0].detail.as_deref(), Some("LOC-30 / develop"));

    *harness.sessions.question.lock().unwrap() = None;
    resume_all(&engine);
    wait_until("the answer", WAIT_LIMIT, || {
        step_reason(&engine, "LOC-30", STEP_DEVELOP).is_none()
    });
    wait_until("the entry to resolve", WAIT_LIMIT, || {
        engine.inbox_entries().is_empty()
    });
    assert_eq!(
        step_status(&engine, "LOC-30", STEP_DEVELOP),
        Some(StepStatus::Running)
    );
    assert!(harness.sessions.is_running(&session));
}

#[test]
fn aborting_a_step_waiting_on_a_question_cancels_the_session_and_resolves_the_entry() {
    let harness = Harness::new("flows_agent_question_abort");
    let engine = harness.engine();
    engine
        .start(ticket("LOC-31"), Some("test-flow"), None)
        .unwrap();
    wait_until("the session", WAIT_LIMIT, || {
        harness.sessions.launch_count() == 1
    });
    let session = harness.sessions.session_of(0);
    *harness.sessions.question.lock().unwrap() = Some(PendingAgentQuestion {
        session_id: QUESTION_SESSION.to_string(),
        tool_use_id: "tool-2".to_string(),
        summary: QUESTION_TEXT.to_string(),
    });
    resume_all(&engine);
    wait_until("the entry", WAIT_LIMIT, || {
        engine.inbox_entries().len() == 1
    });

    engine.abort("LOC-31", ACTOR).unwrap();

    assert!(!harness.sessions.is_running(&session));
    wait_until("the entry to resolve", WAIT_LIMIT, || {
        engine.inbox_entries().is_empty()
    });
}

#[test]
fn a_status_document_is_merged_only_in_the_merged_state() {
    use crate::flows::executor::status_is_merged;
    use crate::pr_status_fixture::pr_status;
    assert!(status_is_merged(&pr_status(json!({ "state": "merged" }))));
    assert!(status_is_merged(&pr_status(json!({ "state": "MERGED" }))));
    assert!(!status_is_merged(&pr_status(json!({ "state": "open" }))));
    assert!(!status_is_merged(&pr_status(json!({}))));
}

#[test]
fn an_idle_recovery_tick_runs_one_indexed_read_and_touches_nothing() {
    let harness = Harness::new("idle-recovery");
    let engine = harness.engine();
    let database = engine.executor().store().database().unwrap();
    resume_all(&engine);
    let root = harness.workspace.path();
    let files_before = aidp_testkit::snapshot_tree::tree_stamps(root);
    let counts_before = database.io_counts();

    assert_eq!(resume_all(&engine), 0);

    let counts_after = database.io_counts();
    assert_eq!(counts_after.1, counts_before.1, "no write");
    assert_eq!(
        counts_after.0 - counts_before.0,
        1,
        "one read of the active flows"
    );
    let mut files_after = aidp_testkit::snapshot_tree::tree_stamps(root);
    let mut files_before = files_before;
    files_after.retain(|name, _| !name.contains("state.db"));
    files_before.retain(|name, _| !name.contains("state.db"));
    assert_eq!(files_after, files_before);
}

fn stored_paused_run(executor: &Executor) {
    let mut state = FlowState::new(EXECUTION_KEY, FlowDef::default());
    state.ticket = ticket(BUSINESS_TICKET_KEY);
    state.status = FlowStatus::Paused;
    state.started_at = Some(executor.now());
    executor
        .store
        .save_state(REPO, &state, &executor.now())
        .unwrap();
}

#[test]
fn an_unreadable_runtime_is_reported_and_never_rewritten() {
    let harness = Harness::new(EXECUTION_KEY);
    let engine = harness.engine();
    let executor = engine.executor();
    stored_paused_run(executor);
    let database = executor.store().database().unwrap();
    database
        .write(|transaction| {
            Ok(transaction.execute(
                "UPDATE flows SET runtime = '{' WHERE key = ?1",
                [EXECUTION_KEY],
            )?)
        })
        .unwrap();

    executor.cancel_manual(EXECUTION_KEY);

    assert!(executor.reconcile(EXECUTION_KEY).is_err());
    let stored: String = database
        .read(|connection| {
            Ok(connection.query_row(
                "SELECT runtime FROM flows WHERE key = ?1",
                [EXECUTION_KEY],
                |row| row.get(0),
            )?)
        })
        .unwrap();
    assert_eq!(stored, "{");
}

#[test]
fn cancelling_manual_sessions_waits_for_the_key_lock() {
    let harness = Harness::new(EXECUTION_KEY);
    let engine = harness.engine();
    let executor = engine.executor();
    stored_paused_run(executor);
    let mut runtime = crate::models::Runtime::default();
    runtime.sessions.insert(
        format!("{MANUAL_LABEL}:0:start_pipeline"),
        "session-1".to_string(),
    );
    executor
        .store
        .save_runtime(REPO, EXECUTION_KEY, &runtime)
        .unwrap();
    harness.sessions.sessions.lock().unwrap().insert(
        "session-1".to_string(),
        (FakeSession::Running, EXECUTION_KEY.to_string()),
    );
    let guard = executor.key_lock(EXECUTION_KEY);

    std::thread::scope(|scope| {
        let held = guard.lock().unwrap();
        let cancelling = scope.spawn(|| executor.cancel_manual(EXECUTION_KEY));
        std::thread::sleep(SHORT_LOCK_WAIT);
        assert_eq!(
            executor.store.load_runtime(REPO, EXECUTION_KEY).sessions,
            runtime.sessions
        );
        drop(held);
        cancelling.join().unwrap();
    });

    assert!(executor
        .store
        .load_runtime(REPO, EXECUTION_KEY)
        .sessions
        .is_empty());
}

fn refuse_writes(executor: &crate::flows::executor::Executor, trigger: &'static str) {
    executor
        .store
        .database()
        .unwrap()
        .write(|transaction| Ok(transaction.execute_batch(trigger)?))
        .unwrap();
}

#[test]
fn a_failed_effect_is_not_recorded_as_applied() {
    let harness = Harness::new("flows_failed_effect");
    let engine = harness.engine();
    let executor = engine.executor();
    stored_paused_run(executor);
    refuse_writes(
        executor,
        "CREATE TRIGGER no_runtime BEFORE UPDATE OF runtime ON flows BEGIN SELECT RAISE(ABORT, 'refused'); END",
    );
    let effect = aidp_flows::Effect {
        id: "gate-resolve".to_string(),
        kind: aidp_flows::EffectKind::ResolveInboxEntry {
            step: "gate".to_string(),
        },
    };
    executor
        .apply_effects(REPO, EXECUTION_KEY, vec![effect])
        .unwrap();
    let (_, state) = executor.load(EXECUTION_KEY).unwrap();
    assert!(!state.effects_applied.contains("gate-resolve"));
}

#[test]
fn a_manual_result_that_could_not_be_delivered_is_kept() {
    let harness = Harness::new("flows_manual_retry");
    let engine = harness.engine();
    let executor = engine.executor();
    stored_paused_run(executor);
    let effect = aidp_flows::machine::effect_id(
        MANUAL_LABEL,
        0,
        aidp_flows::EffectName::StartPipeline.as_str(),
    );
    let mut runtime = executor.store.load_runtime(REPO, EXECUTION_KEY);
    runtime.sessions.insert(effect.clone(), "lost".to_string());
    executor
        .store
        .save_runtime(REPO, EXECUTION_KEY, &runtime)
        .unwrap();
    refuse_writes(
        executor,
        "CREATE TRIGGER no_journal BEFORE INSERT ON flow_journal BEGIN SELECT RAISE(ABORT, 'refused'); END",
    );
    executor.reconcile(EXECUTION_KEY).unwrap();
    let kept = executor.store.load_runtime(REPO, EXECUTION_KEY).sessions;
    assert!(kept.contains_key(&effect));
}

#[test]
fn a_reconcile_adopts_the_live_session_of_the_step_instead_of_launching_another() {
    let harness = Harness::new("flows_adopt");
    let engine = harness.engine();
    engine
        .start(ticket("LOC-21"), Some("test-flow"), None)
        .unwrap();
    wait_step(&engine, "LOC-21", STEP_DEVELOP, StepStatus::Running);
    wait_until("the launch", WAIT_LIMIT, || {
        harness.sessions.launch_count() == 1
    });
    wait_until("the engine to go idle", WAIT_LIMIT, || {
        engine.executor().is_idle()
    });
    let store = engine.executor().store();
    let mut runtime = store.load_runtime(REPO, "LOC-21");
    let recorded = std::mem::take(&mut runtime.sessions);
    store.save_runtime(REPO, "LOC-21", &runtime).unwrap();
    for key in harness.sessions.workspace_keys() {
        harness.sessions.lock.release(&key);
    }

    engine.executor().reconcile("LOC-21").unwrap();

    assert_eq!(harness.sessions.launch_count(), 1);
    assert_eq!(store.load_runtime(REPO, "LOC-21").sessions, recorded);
}
