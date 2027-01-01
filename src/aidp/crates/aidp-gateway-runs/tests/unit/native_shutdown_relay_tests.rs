//! A native shutdown passes on the failure of a session it could not stop, then succeeds on retry.

use super::*;
use aidp_agents::{
    models::{agent_handle::AgentHandle, agent_spec::AgentSpec, enums::agent_error::AgentError},
    AgentControl, AgentEvent, AgentProvider, Capabilities, ExitReason,
};
use aidp_core::process_runner::ScriptedProcessRunner;
use aidp_testkit::{env_guard::EnvGuard, temp_workspace::TempWorkspace};
use std::sync::atomic::AtomicUsize;
use std::sync::mpsc::{channel, Sender};

const TEST_NAME: &str = "native-shutdown-relay";
const STATE: &str = "state";
const PROJECT: &str = "project";
/// The provider a launch uses by default.
const PROVIDER_ID: &str = "claude";
const PROMPT_ENGINE: &str = "prompt";
const PROMPT: &str = "hold";
const HOME: &str = "HOME";
const USERPROFILE: &str = "USERPROFILE";
const VAULT: &str = "AIDP_VAULT";
const OFF: &str = "off";
const CANCEL_FAILED: &str = "controlled cancellation failure";
const WAIT_FAILED: &str = "controlled wait failure";

struct FailingControl {
    phase: Arc<AtomicUsize>,
}
impl AgentControl for FailingControl {
    fn cancel(&self) -> Result<(), AgentError> {
        if self.phase.load(Ordering::SeqCst) == 0 {
            return Err(AgentError::Io(std::io::Error::other(CANCEL_FAILED)));
        }
        Ok(())
    }
    fn wait(&self) -> Result<ExitReason, AgentError> {
        if self.phase.load(Ordering::SeqCst) == 1 {
            return Err(AgentError::Io(std::io::Error::other(WAIT_FAILED)));
        }
        Ok(ExitReason::Cancelled)
    }
    fn reply_permission(&self, _: &str, _: bool) -> Result<(), AgentError> {
        Err(AgentError::UnsupportedControl)
    }
    fn send_message(&self, _: &str, _: &[aidp_agents::AgentImage]) -> Result<(), AgentError> {
        Ok(())
    }
}

/// Keeps every event channel open, so a launched session stays running.
struct FailingProvider {
    phase: Arc<AtomicUsize>,
    events: Mutex<Vec<Sender<AgentEvent>>>,
}
impl AgentProvider for FailingProvider {
    fn id(&self) -> &str {
        PROVIDER_ID
    }
    fn capabilities(&self) -> Capabilities {
        Capabilities::default()
    }
    fn start(&self, _: AgentSpec) -> Result<AgentHandle, AgentError> {
        let (sender, events) = channel();
        lock(&self.events).push(sender);
        let control = FailingControl {
            phase: self.phase.clone(),
        };
        Ok(AgentHandle::new(events, Box::new(control)))
    }
}

#[test]
fn native_shutdown_propagates_cancel_and_wait_failure_and_retains_session_for_retry() {
    let workspace = TempWorkspace::new(TEST_NAME);
    let _environment = EnvGuard::with(&[
        (HOME, Some(workspace.path().to_str().unwrap())),
        (USERPROFILE, Some(workspace.path().to_str().unwrap())),
        (VAULT, Some(OFF)),
    ]);
    let state = workspace.child(STATE);
    let project_dir = workspace.child(PROJECT);
    std::fs::create_dir_all(&project_dir).unwrap();
    let bus = Arc::new(Bus::new());
    let projects = Arc::new(Projects::load(&state));
    let project = projects.add(project_dir.to_str().unwrap());
    let phase = Arc::new(AtomicUsize::new(0));
    let manager = SessionManager::load_with_runner(
        &state,
        bus.clone(),
        projects.clone(),
        Arc::new(ScriptedProcessRunner::new()),
    )
    .with_provider(
        PROVIDER_ID,
        Arc::new(FailingProvider {
            phase: phase.clone(),
            events: Mutex::default(),
        }),
    );
    let aidp_gateway_base::models::launch::Launch::Started(record) = manager
        .start(aidp_gateway_base::models::start_request::StartRequest {
            project_id: project.id,
            engine: Some(PROMPT_ENGINE.to_string()),
            prompt: Some(PROMPT.to_string()),
            ..Default::default()
        })
        .unwrap()
    else {
        panic!("expected an immediate launch");
    };
    let id = record.id.clone();
    let native = NativeRunManager::new(
        NativeDeps::new(
            manager.clone(),
            projects,
            bus,
            Arc::new(aidp_gateway_base::models::budget_guard::AlwaysAllow),
            Arc::new(aidp_gateway_base::models::local_lock::LocalLock::default()),
            &state,
            None,
        )
        .with_default_vault(PathBuf::new()),
    );
    for (current_phase, message) in [(0, CANCEL_FAILED), (1, WAIT_FAILED)] {
        phase.store(current_phase, Ordering::SeqCst);
        assert!(native
            .try_shutdown()
            .unwrap_err()
            .to_string()
            .contains(message));
        assert_eq!(
            manager.get(&id).unwrap().status,
            aidp_gateway_base::models::enums::session_status::SessionStatus::Running
        );
    }
    phase.store(2, Ordering::SeqCst);
    native.try_shutdown().unwrap();
    assert_eq!(
        manager.get(&id).unwrap().status,
        aidp_gateway_base::models::enums::session_status::SessionStatus::Orphaned
    );
    native.try_shutdown().unwrap();
}
