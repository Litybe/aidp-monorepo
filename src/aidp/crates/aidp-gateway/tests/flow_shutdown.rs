use aidp_core::clock::SystemClock;
use aidp_core::id::SystemIdGen;
use aidp_core::{
    models::process::ProcessSpec,
    process_runner::{ProcessRunner, SpawnedChild},
};
use aidp_flows::{ActionOutcome, FlowDef, FlowStatus};
use aidp_gateway_base::bus::Bus;
use aidp_gateway_base::models::flow_engine_config::FlowEngineConfig;
use aidp_gateway_base::models::local_lock::LocalLock;
use aidp_gateway_base::models::{
    action_context::ActionContext, budget_guard::AlwaysAllow, enums::session_state::SessionState,
    project_ref::ProjectRef,
};
use aidp_gateway_flows::flows::recovery::resume_all;
use aidp_gateway_flows::flows::FlowEngine;
use aidp_gateway_flows::models::Ports;
use aidp_gateway_flows::{
    flows::registry::{FlowAction, NoopAction, Registry, SessionPort},
    models::{enums::SessionStart, PipelineLaunch},
};
use aidp_testkit::temp_workspace::TempWorkspace;
use aidp_testkit::wait::wait_until;
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::Output;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

const ACTION: &str = "owned-process";
const KEY: &str = "TEST-41";
const REPO: &str = "shutdown-repo";
const VAULT: &str = "vault";
const STATE: &str = "state";
const FLOW: &str = include_str!("fixtures/flow_shutdown/action.yaml");
const LIMIT: Duration = Duration::from_secs(15);
const OWNED_PROGRAM: &str = "owned-program";
const KILL_ONLY: &str = "the whole tree must be killed";
const OUTPUT_REFUSED: &str = "output is not used by this action";
const NO_PIPELINE: &str = "unexpected pipeline";

struct Sessions(PathBuf);
impl SessionPort for Sessions {
    fn project_for(&self, _: &Value) -> Option<ProjectRef> {
        Some(ProjectRef {
            id: REPO.into(),
            repo: REPO.into(),
            path: self.0.clone(),
        })
    }
    fn start(&self, _: &PipelineLaunch) -> anyhow::Result<SessionStart> {
        anyhow::bail!(NO_PIPELINE)
    }
    fn state(&self, _: &str) -> SessionState {
        SessionState::Gone
    }
    fn cancel(&self, _: &str) {}
}

#[derive(Serialize)]
struct Ticket {
    key: &'static str,
}

struct ChildAction(ProcessSpec);
impl FlowAction for ChildAction {
    fn writes(&self) -> bool {
        true
    }
    fn run(&self, context: &ActionContext<'_>, _: &BTreeMap<String, Value>) -> ActionOutcome {
        let result = context
            .runner
            .spawn(&self.0)
            .and_then(|mut child| child.wait());
        match result {
            Ok(_) => ActionOutcome::Ok(BTreeMap::new()),
            Err(error) => ActionOutcome::TechnicalError(error.to_string()),
        }
    }
}

/// Which calls the stub process received.
#[derive(Default)]
struct Processes {
    spawned: AtomicBool,
    owned: AtomicBool,
    tree_killed: AtomicBool,
}

struct StubRunner(Arc<Processes>);
impl ProcessRunner for StubRunner {
    fn output(&self, _: &ProcessSpec) -> std::io::Result<Output> {
        Err(std::io::Error::other(OUTPUT_REFUSED))
    }
    fn spawn(&self, spec: &ProcessSpec) -> std::io::Result<Box<dyn SpawnedChild>> {
        self.0
            .owned
            .store(spec.owned_process_group, Ordering::SeqCst);
        self.0.spawned.store(true, Ordering::SeqCst);
        Ok(Box::new(StubChild(self.0.clone())))
    }
}

/// A child that stays alive until its tree is killed.
struct StubChild(Arc<Processes>);
impl SpawnedChild for StubChild {
    fn take_stdout(&mut self) -> Option<Box<dyn Read + Send>> {
        None
    }
    fn take_stdin(&mut self) -> Option<Box<dyn Write + Send>> {
        None
    }
    fn id(&self) -> Option<u32> {
        None
    }
    fn wait(&mut self) -> std::io::Result<i32> {
        wait_until("the process tree killed", LIMIT, || {
            self.0.tree_killed.load(Ordering::SeqCst)
        });
        Ok(0)
    }
    fn try_wait(&mut self) -> std::io::Result<Option<i32>> {
        Ok(self.0.tree_killed.load(Ordering::SeqCst).then_some(0))
    }
    fn kill(&mut self) -> std::io::Result<()> {
        Err(std::io::Error::other(KILL_ONLY))
    }
    fn kill_tree(&mut self) -> std::io::Result<()> {
        self.0.tree_killed.store(true, Ordering::SeqCst);
        Ok(())
    }
}

fn engine(
    workspace: &TempWorkspace,
    action: Arc<dyn FlowAction>,
    processes: &Arc<Processes>,
) -> Arc<FlowEngine> {
    let mut registry = Registry::with_builtins();
    registry.register_action(ACTION, action);
    FlowEngine::new(
        workspace.child(VAULT),
        workspace.child(STATE),
        registry,
        Ports {
            sessions: Arc::new(Sessions(workspace.path().to_path_buf())),
            budget: Arc::new(AlwaysAllow),
            lock: Arc::new(LocalLock::default()),
            bus: Arc::new(Bus::new()),
            clock: Arc::new(SystemClock),
            ids: Arc::new(SystemIdGen),
            runner: Arc::new(StubRunner(processes.clone())),
            lock_wait: LIMIT,
        },
        FlowEngineConfig::default(),
    )
}

#[test]
fn shutdown_kills_the_owned_process_tree_and_preserves_resumable_flow() {
    let workspace = TempWorkspace::new(ACTION);
    let processes = Arc::new(Processes::default());
    let action = ChildAction(ProcessSpec::new(OWNED_PROGRAM));
    let engine = engine(&workspace, Arc::new(action), &processes);
    engine
        .start_with_def(
            serde_json::to_value(Ticket { key: KEY }).unwrap(),
            FlowDef::from_yaml(FLOW).unwrap(),
            None,
        )
        .unwrap();
    wait_until("the process spawned", LIMIT, || {
        processes.spawned.load(Ordering::SeqCst)
    });
    assert!(processes.owned.load(Ordering::SeqCst));
    assert!(!processes.tree_killed.load(Ordering::SeqCst));
    let before = serde_json::to_value(engine.get(KEY).unwrap()).unwrap();
    assert_eq!(engine.get(KEY).unwrap().status, FlowStatus::Running);
    engine.shutdown().unwrap();
    assert!(processes.tree_killed.load(Ordering::SeqCst));
    assert!(engine.executor().is_idle());
    assert_eq!(
        serde_json::to_value(engine.get(KEY).unwrap()).unwrap(),
        before
    );
    assert!(engine
        .start_with_def(
            serde_json::to_value(Ticket { key: KEY }).unwrap(),
            FlowDef::from_yaml(FLOW).unwrap(),
            None
        )
        .is_err());
    let restarted = self::engine(&workspace, Arc::new(NoopAction), &processes);
    assert_eq!(resume_all(&restarted), 1);
    wait_until("the resumed flow done", LIMIT, || {
        restarted.get(KEY).unwrap().status == FlowStatus::Done
    });
    restarted.shutdown().unwrap();
}
