//! Native runs: the daemon executes a v7 run itself, one headless session per stage,
//! following the execution plan compiled by aidp-core.

pub mod agent_board;
pub mod agent_job_builder;
pub mod agent_verdict;
pub mod autonomy;
pub mod dispatch;
pub mod exec_loop;
pub mod external_session;
pub mod http_routes;
pub mod knowledge_block;
pub mod plan_slots;
pub mod recovery;
pub mod reply;
pub mod scope_guard;
pub mod state;
pub mod task_isolation;

use crate::model_service::ModelService;
use crate::models::enums::native_reason::NativeReason;
use crate::models::enums::RunMachineEvent;
use crate::pr_workspace_holder;
use aidp_core::domain_error::DomainError;
use aidp_core::git::{Git, GitCli};
use aidp_core::models::constants::run_inputs::INPUT_PROMPT;
use aidp_core::models::enums::run_mode::RunMode;
use aidp_core::models::enums::run_status::RunStatus;
use aidp_core::models::no_usage::NoUsage;
use aidp_core::models::run_record::RunFilter;
use aidp_core::models::run_summary::RunSummary;
use aidp_core::models::vault::Vault;
use aidp_core::process_runner::ProcessRunner;
use aidp_core::run::row::is_row_of;
use aidp_core::run::system_ports::SystemPorts;
use aidp_core::{
    models::constants::run_inputs::{INPUT_JIRA_KEY, INPUT_TARGET},
    run,
};
use aidp_core::{models::pipeline::Pipeline, pipeline};
use aidp_gateway_base::bus::Bus;
use aidp_gateway_base::models::agent_claim::AgentClaim;
use aidp_gateway_base::models::agent_claim_request::AgentClaimRequest;
use aidp_gateway_base::models::agent_heartbeat::AgentHeartbeat;
use aidp_gateway_base::models::agent_heartbeat_request::AgentHeartbeatRequest;
use aidp_gateway_base::models::agent_job_ack::AgentJobAck;
use aidp_gateway_base::models::agent_job_result::AgentJobResult;
use aidp_gateway_base::models::agent_job_summary::AgentJobSummary;
use aidp_gateway_base::models::budget_guard::BudgetGuard;
use aidp_gateway_base::models::constants::agent_jobs::{AGENT_JOBS_DIR, ERROR_FOREIGN_JOB};
use aidp_gateway_base::models::constants::pr_workspace_holder::HOLDER_THREAD_SUFFIX;
use aidp_gateway_base::models::constants::session_sql::SESSION_PURGE_BATCH;
use aidp_gateway_base::models::enums::agent_executor::AgentExecutor;
use aidp_gateway_base::models::enums::native_stage_status::NativeStageStatus;
use aidp_gateway_base::models::native_run_start::StartNativeRun;
use aidp_gateway_base::models::native_run_view::NativeRunView;
use aidp_gateway_base::models::native_stage_view::NativeStageView;
use aidp_gateway_base::models::pr_workspace_holder::PrWorkspaceHolder;
use aidp_gateway_base::models::unsettled_runs::UnsettledRuns;
use aidp_gateway_base::models::workspace_lock::WorkspaceLock;
use aidp_gateway_base::threads;
use aidp_gateway_sessions::projects::Projects;
use aidp_gateway_sessions::sessions::SessionManager;
use aidp_util::names::{PROJECT_FLOW_DIR, TEMPLATES_DIR};
use aidp_util::sync::lock;
use exec_loop::{run_lock_key, RunExec};
use state::{stored_view, RunControl, RunStore};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Bus event published when a run begins executing.
pub const EVENT_RUN_STARTED: &str = "run.started";
/// Bus event published when a stage, task or shard changes state, and when a run pauses.
pub const EVENT_RUN_STAGE_CHANGED: &str = "run.stage_changed";
/// Bus event published when a run stops at a gate.
pub const EVENT_RUN_WAITING_GATE: &str = "run.waiting_gate";
/// Bus event published when a run is done, failed or cancelled.
pub const EVENT_RUN_ENDED: &str = "run.ended";

const THREAD_PREFIX: &str = "native-run-";
const THREAD_NAME: &str = "native-run";
const DEFAULT_POLL: Duration = Duration::from_millis(200);
const LOCK_RETRY: Duration = Duration::from_millis(20);
const LOCK_WAIT: Duration = Duration::from_secs(2);
const WAIT_POLL: Duration = Duration::from_millis(50);
const EXECUTOR_PANIC: &str = "the executor thread panicked";

/// The stage the run is on: the one running, else the head of the plan, else the template id.
fn current_stage(view: &NativeRunView) -> String {
    view.stages
        .iter()
        .find(|row| row.status == NativeStageStatus::Running)
        .map(|row| row.name.clone())
        .or_else(|| view.plan.first().and_then(|layer| layer.first()).cloned())
        .unwrap_or_else(|| view.template_id.clone())
}

/// The pull request a run works on, from its `pr_number`, `pr` or `target` input or its start target.
fn run_pr_number(view: &NativeRunView) -> Option<u64> {
    pr_workspace_holder::pr_number_of(&seeded_inputs(&view.request))
}

/// The vault a run keeps its directory in: none under `no_vault`, the request's own, else the global one.
fn run_vault(
    request: &StartNativeRun,
    workspace: &Path,
    default_vault: Option<&Path>,
) -> Option<Vault> {
    if request.no_vault {
        return None;
    }
    match request.vault.as_deref() {
        Some(root) => aidp_core::vault::resolve(Some(root), workspace),
        None => match default_vault {
            Some(root) => aidp_util::paths::non_empty(root)
                .and_then(|root| aidp_core::vault::resolve(Some(root), workspace)),
            None => aidp_core::vault::resolve_global(),
        },
    }
}

/// Keeps the vault holder file of a run on a PR branch pointing at its current stage.
struct HolderWatch {
    finished: Arc<AtomicBool>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl HolderWatch {
    /// Starts watching; inert when the run has no pull request or no vault is configured.
    fn start(store: &Arc<RunStore>, default_vault: Option<&Path>) -> HolderWatch {
        let finished = Arc::new(AtomicBool::new(false));
        let view = store.view();
        let target =
            run_pr_number(&view).zip(run_vault(&view.request, &view.workspace, default_vault));
        let Some((number, vault)) = target else {
            return HolderWatch {
                finished,
                handle: None,
            };
        };
        let segment = aidp_core::vault::repo_segment(&view.workspace);
        let watched = store.clone();
        let flag = finished.clone();
        let handle = std::thread::Builder::new()
            .name(format!("{THREAD_PREFIX}{HOLDER_THREAD_SUFFIX}"))
            .spawn(move || {
                let mut recorded: Option<PrWorkspaceHolder> = None;
                while !flag.load(Ordering::SeqCst) {
                    let (stage, run_id) =
                        watched.read_view(|view| (current_stage(view), view.run_id.clone()));
                    let held_stage = recorded.as_ref().map(|held| held.stage.as_str());
                    if held_stage != Some(stage.as_str()) {
                        let holder = PrWorkspaceHolder {
                            stage,
                            run_id: Some(run_id.clone()),
                            session_id: None,
                            acquired_at: aidp_gateway_base::time::now_iso(),
                        };
                        match pr_workspace_holder::write(&vault.root, &segment, number, &holder) {
                            Ok(()) => recorded = Some(holder),
                            Err(error) => tracing::warn!(%error, "workspace holder not recorded"),
                        }
                    }
                    std::thread::sleep(DEFAULT_POLL);
                }
                if let Some(holder) = recorded {
                    pr_workspace_holder::release(&vault.root, &segment, number, &holder);
                }
            })
            .map_err(|error| tracing::warn!(%error, "workspace holder watch not started"))
            .ok();
        HolderWatch { finished, handle }
    }

    /// Stops the watch and waits for the holder file to be removed.
    fn finish(self) {
        self.finished.store(true, Ordering::SeqCst);
        if let Some(handle) = self.handle {
            let _ = handle.join();
        }
    }
}

/// Every stage named by the plan `layers`, loop bodies included.
fn stages_of(pipe: &Pipeline, layers: &[Vec<String>]) -> Vec<String> {
    let mut names = Vec::new();
    for name in layers.iter().flatten() {
        names.push(name.clone());
        if let Some(stage) = pipeline::find_stage(pipe, name) {
            names.extend(stage.body.iter().map(|inner| inner.name.clone()));
        }
    }
    names
}

/// Rows a retry runs again: failed, cancelled, or skipped only because a dependency failed.
fn is_retryable(row: &NativeStageView) -> bool {
    match row.status {
        NativeStageStatus::Failed | NativeStageStatus::Cancelled => true,
        NativeStageStatus::Skipped => {
            row.reason.as_deref() == Some(NativeReason::DependencyFailed.as_str())
        }
        _ => false,
    }
}

/// What native runs need from the daemon.
pub struct NativeDeps {
    pub default_vault: Option<PathBuf>,
    pub sessions: Arc<SessionManager>,
    pub projects: Arc<Projects>,
    pub bus: Arc<Bus>,
    /// Decides whether a stage session may start now; the guard waits, it never fails a stage.
    pub budget: Arc<dyn BudgetGuard>,
    /// Keeps a run on one executor thread.
    pub lock: Arc<dyn WorkspaceLock>,
    /// Gateway state directory, holding the memory index the knowledge blocks read.
    pub gateway_dir: PathBuf,
    /// Skill root holding `templates/` and `agents/`.
    pub skill_root: Option<PathBuf>,
    /// How often a stage session is polled for its end.
    pub poll_interval: Duration,
    /// The daemon's embedding model, lent to the knowledge blocks; without it they are lexical.
    pub model: Option<Arc<ModelService>>,
    /// Runs the `git` commands of the scope guard and of the task isolation.
    pub runner: Arc<dyn ProcessRunner>,
    /// Reads the repository of a run when it starts and when a stage ends.
    pub git: Arc<dyn Git>,
}

impl NativeDeps {
    /// The state database holding the runs of this daemon.
    pub fn database(&self) -> anyhow::Result<Arc<aidp_state::db::StateDb>> {
        aidp_state::db::StateDb::shared(&aidp_state::paths::db_path(&self.gateway_dir))
    }

    pub fn new(
        sessions: Arc<SessionManager>,
        projects: Arc<Projects>,
        bus: Arc<Bus>,
        budget: Arc<dyn BudgetGuard>,
        lock: Arc<dyn WorkspaceLock>,
        state_dir: &Path,
        skill_root: Option<PathBuf>,
    ) -> Self {
        NativeDeps {
            default_vault: None,
            sessions,
            projects,
            bus,
            budget,
            lock,
            gateway_dir: state_dir.to_path_buf(),
            skill_root,
            poll_interval: DEFAULT_POLL,
            model: None,
            runner: aidp_core::host_runner::current(),
            git: Arc::new(GitCli),
        }
    }

    /// Replaces the process runner and the git adapter the runs use.
    pub fn with_git(mut self, runner: Arc<dyn ProcessRunner>, git: Arc<dyn Git>) -> Self {
        self.runner = runner;
        self.git = git;
        self
    }

    /// Lends the daemon's embedding model to the knowledge blocks of the runs.
    pub fn with_model_service(mut self, model: Arc<ModelService>) -> Self {
        self.model = Some(model);
        self
    }

    /// Pins the host's vault; an empty path disables it instead of reading user configuration.
    pub fn with_default_vault(mut self, vault: PathBuf) -> Self {
        self.default_vault = Some(vault);
        self
    }
}

struct LiveRun {
    store: Arc<RunStore>,
    pipe: Arc<Pipeline>,
    control: Arc<RunControl>,
}

impl LiveRun {
    fn uses_external_agents(&self) -> bool {
        self.store
            .read_view(|view| view.request.agent_executor == AgentExecutor::External)
    }

    /// The agent board of the run, loaded from its directory on first use.
    fn open_board(&self) -> anyhow::Result<&agent_board::AgentBoard> {
        self.control
            .board
            .ensure_open(&self.store.run_dir(), aidp_gateway_base::time::now_ms())?;
        Ok(&self.control.board)
    }

    /// Closes every open agent job as cancelled; the run thread and late results see it.
    fn close_agent_jobs(&self) {
        if !self.uses_external_agents() {
            return;
        }
        let closed = self.open_board().and_then(|board| board.cancel_all());
        if let Err(error) = closed {
            tracing::warn!(%error, "agent jobs not closed");
        }
    }
}

/// Starts, tracks, controls and recovers native runs.
pub struct NativeRunManager {
    deps: Arc<NativeDeps>,
    live: Mutex<HashMap<String, Arc<LiveRun>>>,
    start_guard: Mutex<()>,
    executor_guard: Mutex<()>,
    stopping: AtomicBool,
    executors: Mutex<Vec<std::thread::JoinHandle<()>>>,
}

impl NativeRunManager {
    /// The write counter of the run's row; changes with every save of the run, `None` when unknown.
    pub fn revision(&self, run_id: &str) -> Option<i64> {
        self.deps
            .database()
            .and_then(|database| aidp_core::run::revision(&database, run_id))
            .map_err(|error| tracing::warn!(run = run_id, "run revision not read: {error:#}"))
            .ok()
            .flatten()
    }
}

fn not_found(message: String) -> anyhow::Error {
    DomainError::NotFound(message).into()
}

fn conflict(message: String) -> anyhow::Error {
    DomainError::Conflict(message).into()
}

/// The request inputs plus `target` seeded from the start target, and `jira_key`
/// too unless a non-empty `prompt` makes the run prompt-driven.
fn seeded_inputs(
    request: &StartNativeRun,
) -> std::collections::BTreeMap<String, serde_json::Value> {
    let mut inputs = request.inputs.clone();
    let prompt_driven = inputs
        .get(INPUT_PROMPT)
        .and_then(serde_json::Value::as_str)
        .is_some_and(|prompt| !prompt.trim().is_empty());
    if let Some(target) = request.target.as_ref().or(request.ticket.as_ref()) {
        let value = serde_json::Value::String(target.clone());
        inputs
            .entry(INPUT_TARGET.to_string())
            .or_insert_with(|| value.clone());
        if !prompt_driven {
            inputs.entry(INPUT_JIRA_KEY.to_string()).or_insert(value);
        }
    }
    inputs
}

/// The `--inputs` object of a run.
fn inputs_of(request: &StartNativeRun) -> serde_json::Value {
    serde_json::to_value(seeded_inputs(request)).unwrap_or_default()
}

impl NativeRunManager {
    pub fn new(deps: NativeDeps) -> Arc<Self> {
        Arc::new(NativeRunManager {
            deps: Arc::new(deps),
            live: Mutex::new(HashMap::new()),
            start_guard: Mutex::new(()),
            executor_guard: Mutex::new(()),
            stopping: AtomicBool::new(false),
            executors: Mutex::new(Vec::new()),
        })
    }

    /// Skill root holding the pipeline templates, when one is configured.
    pub fn skill_root(&self) -> Option<&Path> {
        self.deps.skill_root.as_deref()
    }

    pub(super) fn deps(&self) -> &Arc<NativeDeps> {
        &self.deps
    }

    /// Creates the run, with the same identity and vault folder `aidp run init` gives, and starts it.
    pub fn start(self: &Arc<Self>, request: StartNativeRun) -> anyhow::Result<String> {
        let _guard = lock(&self.start_guard);
        self.require_running()?;
        if let Some(client_request_id) = request.client_request_id.as_deref() {
            if client_request_id.trim().is_empty() {
                anyhow::bail!(
                    aidp_gateway_base::models::constants::flow_execution::EMPTY_CLIENT_REQUEST_ID
                );
            }
            let database = self.deps.database()?;
            if let Some(existing) = run::find_by_client_request_id(&database, client_request_id)?
                .and_then(|record| self.live_or_stored(&record))
            {
                if serde_json::to_value(&existing.request)? == serde_json::to_value(&request)? {
                    return Ok(existing.run_id);
                }
                return Err(conflict(format!(
                    "client request `{client_request_id}` already has different parameters"
                )));
            }
        }
        aidp_gateway_base::models::flow_execution_policy::validate_mcp_configuration(
            request.limits.mcp_servers.as_deref(),
        )?;
        self.deps
            .sessions
            .mcp_configurations()
            .resolve(request.limits.mcp_config_id.as_deref())?;
        let project = self
            .deps
            .projects
            .get(&request.project_id)
            .ok_or_else(|| not_found("project not found".to_string()))?;
        let workspace = request
            .workspace
            .clone()
            .unwrap_or_else(|| PathBuf::from(&project.path));
        let template = self.resolve_template(&request.template_id, &workspace)?;
        let vault = run_vault(&request, &workspace, self.deps.default_vault.as_deref());
        let git = self.deps.git.clone();
        let system = SystemPorts::default();
        let ports = system.ports(git.as_ref(), &NoUsage, self.deps.runner.as_ref());
        let mut state = run::init_with_mode(
            &template,
            &workspace,
            inputs_of(&request),
            vault.as_ref(),
            &ports,
            Some(RunMode::Native),
        )?;
        aidp_core::model_policy::apply(
            &mut state,
            vault
                .as_ref()
                .and_then(|resolved| aidp_tickets::state_access::config_file(&resolved.root).ok())
                .as_deref(),
            &Default::default(),
        );
        let run_id = state.run_id.clone();
        let store = Arc::new(RunStore::create_in(
            self.deps.database()?,
            state,
            &request,
            workspace,
        )?);
        self.adopt(store)?;
        Ok(run_id)
    }

    fn resolve_template(&self, template: &str, workspace: &Path) -> anyhow::Result<PathBuf> {
        let direct = PathBuf::from(template);
        if direct.is_file() {
            return Ok(direct);
        }
        let mut roots: Vec<PathBuf> = Vec::new();
        if let Some(root) = &self.deps.skill_root {
            roots.push(root.join(TEMPLATES_DIR));
        }
        roots.push(workspace.join(PROJECT_FLOW_DIR));
        let refs: Vec<&Path> = roots.iter().map(PathBuf::as_path).collect();
        pipeline::discover(&refs)?
            .into_iter()
            .find(|(id, _)| id == template)
            .map(|(_, path)| path)
            .ok_or_else(|| not_found(format!("pipeline not found: {template}")))
    }

    /// Registers a loaded run and starts its executor thread.
    pub(super) fn adopt(self: &Arc<Self>, store: Arc<RunStore>) -> anyhow::Result<()> {
        let live = self.register(store)?;
        self.spawn(live)
    }

    fn register(&self, store: Arc<RunStore>) -> anyhow::Result<Arc<LiveRun>> {
        let pipe = Arc::new(pipeline::load(&store.pipeline_path())?);
        let live = Arc::new(LiveRun {
            store,
            pipe,
            control: Arc::new(RunControl::default()),
        });
        let run_id = live.store.run_id();
        Ok(lock(&self.live).entry(run_id).or_insert(live).clone())
    }

    /// The live run, or the run loaded from the index (registered, not started).
    fn live_or_load(&self, run_id: &str) -> anyhow::Result<Arc<LiveRun>> {
        if let Some(found) = lock(&self.live).get(run_id) {
            return Ok(found.clone());
        }
        let database = self.deps.database()?;
        let store = RunStore::open(&database, run_id).map_err(|error| {
            match error.downcast_ref::<DomainError>() {
                Some(DomainError::NotFound(_)) => not_found(format!("no run `{run_id}`")),
                _ => error,
            }
        })?;
        self.register(Arc::new(store))
    }

    fn spawn(self: &Arc<Self>, live: Arc<LiveRun>) -> anyhow::Result<()> {
        let _admission = lock(&self.executor_guard);
        self.require_running()?;
        let key = run_lock_key(&live.store.run_id());
        let started = Instant::now();
        while !self.deps.lock.try_acquire(&key) {
            if started.elapsed() > LOCK_WAIT {
                return Err(conflict(format!(
                    "run {} is still executing",
                    live.store.run_id()
                )));
            }
            std::thread::sleep(LOCK_RETRY);
        }
        let deps = self.deps.clone();
        let holder_watch = Arc::new(Mutex::new(Some(HolderWatch::start(
            &live.store,
            self.deps.default_vault.as_deref(),
        ))));
        let watch_for_thread = holder_watch.clone();
        let lock_key = key.clone();
        let spawned = std::thread::Builder::new()
            .name(format!("{THREAD_PREFIX}{}", live.store.run_id()))
            .spawn(move || {
                let exec = RunExec::new(
                    deps.clone(),
                    live.store.clone(),
                    live.pipe.clone(),
                    live.control.clone(),
                );
                if threads::guarded(THREAD_NAME, || exec.run()).is_none() {
                    let _ = live
                        .store
                        .transition(RunMachineEvent::Failed, Some(EXECUTOR_PANIC.to_string()));
                }
                if let Some(watch) = lock(&watch_for_thread).take() {
                    watch.finish();
                }
                let cancel_missed = || {
                    live.control.is_cancelled()
                        && !live.control.is_suspended()
                        && !live.store.status().is_terminal()
                };
                let apply_cancel = || {
                    if cancel_missed() {
                        if let Err(error) = exec.cancel_idle() {
                            tracing::warn!(%error, "cancellation not persisted");
                        }
                    }
                };
                apply_cancel();
                deps.lock.release(&key);
                if cancel_missed() && deps.lock.try_acquire(&key) {
                    apply_cancel();
                    deps.lock.release(&key);
                }
            });
        match spawned {
            Ok(handle) => {
                let mut executors = lock(&self.executors);
                let mut index = 0;
                while index < executors.len() {
                    if executors[index].is_finished() {
                        let _ = executors.swap_remove(index).join();
                    } else {
                        index += 1;
                    }
                }
                executors.push(handle);
            }
            Err(error) => {
                if let Some(watch) = lock(&holder_watch).take() {
                    watch.finish();
                }
                self.deps.lock.release(&lock_key);
                return Err(error.into());
            }
        }
        Ok(())
    }

    fn require_running(&self) -> anyhow::Result<()> {
        if self.stopping.load(Ordering::SeqCst) {
            return Err(DomainError::ShuttingDown.into());
        }
        Ok(())
    }

    /// Quiesces executors, preserves restart state, and releases every run lock before returning.
    pub fn shutdown(&self) {
        if let Err(error) = self.try_shutdown() {
            tracing::warn!(%error, "native manager shutdown could not confirm every agent stopped");
        }
    }

    /// Keeps suspended runs and owned executors available when agent shutdown needs a retry.
    pub fn try_shutdown(&self) -> anyhow::Result<()> {
        let _starts = lock(&self.start_guard);
        let _admission = lock(&self.executor_guard);
        self.stopping.store(true, Ordering::SeqCst);
        for live in lock(&self.live).values() {
            live.close_agent_jobs();
            live.store.freeze();
            live.control.suspend();
        }
        self.deps.sessions.try_shutdown()?;
        let mut join_failed = false;
        for handle in std::mem::take(&mut *lock(&self.executors)) {
            join_failed |= handle.join().is_err();
        }
        anyhow::ensure!(
            !join_failed,
            aidp_gateway_base::models::constants::flow_shutdown::JOIN_FAILED
        );
        Ok(())
    }

    /// The run as the API shows it: the live copy when the daemon runs it, else the stored view.
    pub fn get(&self, run_id: &str) -> Option<NativeRunView> {
        self.try_get(run_id)
            .map_err(|error| tracing::warn!(run = run_id, "run not read: {error:#}"))
            .ok()
            .flatten()
    }

    /// [`Self::get`] telling an absent run (`None`) from one that cannot be read.
    pub fn try_get(&self, run_id: &str) -> anyhow::Result<Option<NativeRunView>> {
        if let Some(found) = lock(&self.live).get(run_id) {
            return Ok(Some(found.store.view()));
        }
        let database = self.deps.database()?;
        let Some(text) = run::find_summary(&database, run_id)?.and_then(|record| record.native)
        else {
            return Ok(None);
        };
        let view = serde_json::from_str(&text).map_err(|error| {
            DomainError::Io(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!("daemon view of run `{run_id}` unreadable: {error}"),
            ))
        })?;
        Ok(Some(view))
    }

    /// Every known run, newest first.
    pub fn list(&self) -> Vec<NativeRunView> {
        self.try_list()
            .map_err(|error| tracing::warn!("runs not listed: {error:#}"))
            .unwrap_or_default()
    }

    /// [`Self::list`] answering the database failure instead of an empty list.
    pub fn try_list(&self) -> anyhow::Result<Vec<NativeRunView>> {
        let filter = RunFilter {
            with_native: true,
            ..RunFilter::default()
        };
        let database = self.deps.database()?;
        Ok(run::list_summaries(&database, &filter)?
            .iter()
            .filter_map(|record| self.live_or_stored(record))
            .collect())
    }

    /// The live and non-final runs, newest first, and the runs found final for the first time.
    /// One indexed query: nothing is opened for a run reported before.
    pub fn list_unsettled(&self) -> UnsettledRuns {
        let mut found = UnsettledRuns::default();
        let records = self
            .deps
            .database()
            .and_then(|database| run::list_unsettled(&database))
            .map_err(|error| tracing::warn!("unsettled runs not listed: {error:#}"))
            .unwrap_or_default();
        for record in records {
            let Some(view) = self.live_or_stored(&record) else {
                continue;
            };
            if record.is_final {
                found.newly_settled.push(view);
            } else {
                found.open.push(view);
            }
        }
        found
    }

    fn live_or_stored(&self, record: &RunSummary) -> Option<NativeRunView> {
        if let Some(found) = lock(&self.live).get(&record.run_id) {
            return Some(found.store.view());
        }
        stored_view(record.native.as_deref())
    }

    /// Waits until the run is no longer executing: done, failed, cancelled, paused or at a gate.
    pub fn wait_for(&self, run_id: &str, timeout: Duration) -> Option<NativeRunView> {
        let started = Instant::now();
        loop {
            let view = self.get(run_id)?;
            let busy = self.deps.lock.is_busy(&run_lock_key(run_id));
            let settled = !matches!(view.status, RunStatus::Pending | RunStatus::Running);
            if (settled && !busy) || started.elapsed() > timeout {
                return Some(view);
            }
            std::thread::sleep(WAIT_POLL);
        }
    }

    /// Stops every live session of the run and marks it cancelled.
    pub fn cancel(self: &Arc<Self>, run_id: &str) -> anyhow::Result<()> {
        let _admission = lock(&self.start_guard);
        self.require_running()?;
        let live = self.live_or_load(run_id)?;
        if live.store.status().is_terminal() {
            return Err(conflict(format!("run {run_id} already ended")));
        }
        live.close_agent_jobs();
        live.control.cancel();
        self.cancel_live_sessions(&live);
        if !self.deps.lock.is_busy(&run_lock_key(run_id)) {
            let exec = RunExec::new(
                self.deps.clone(),
                live.store.clone(),
                live.pipe.clone(),
                live.control.clone(),
            );
            if let Err(error) = exec.cancel_idle() {
                return match live.store.status() {
                    RunStatus::Cancelled => Ok(()),
                    status if status.is_terminal() => {
                        Err(conflict(format!("run {run_id} already ended")))
                    }
                    _ => Err(error),
                };
            }
        }
        Ok(())
    }

    /// Runs the failed or cancelled rows of `stage` and their dependents again, and resumes the run.
    pub fn retry(self: &Arc<Self>, run_id: &str, stage: &str) -> anyhow::Result<()> {
        self.with_paused_run(run_id, |live| {
            let rows: Vec<String> = live
                .store
                .view()
                .stages
                .iter()
                .filter(|row| is_row_of(&row.name, stage))
                .filter(|row| is_retryable(row))
                .map(|row| row.name.clone())
                .collect();
            if rows.is_empty() {
                return Err(not_found(format!("stage `{stage}` has nothing to retry")));
            }
            live.store.reset_and_resume(&rows)
        })
    }

    /// Runs every failed or cancelled row of a paused run again, and resumes it.
    pub fn retry_failed(self: &Arc<Self>, run_id: &str) -> anyhow::Result<()> {
        self.with_paused_run(run_id, |live| {
            let rows: Vec<String> = live
                .store
                .view()
                .stages
                .iter()
                .filter(|row| is_retryable(row))
                .map(|row| row.name.clone())
                .collect();
            if rows.is_empty() {
                return Err(not_found(format!("run `{run_id}` has nothing to retry")));
            }
            live.store.reset_and_resume(&rows)
        })
    }

    /// Resumes a paused run from `stage`: the rows of that stage and of every later layer of the plan go back to pending.
    pub fn retry_from(self: &Arc<Self>, run_id: &str, stage: &str) -> anyhow::Result<()> {
        self.with_paused_run(run_id, |live| {
            let view = live.store.view();
            let Some(layer) = view
                .plan
                .iter()
                .position(|names| names.iter().any(|name| name == stage))
            else {
                return Err(not_found(format!("stage `{stage}` is not in run {run_id}")));
            };
            let from_here = stages_of(&live.pipe, &view.plan[layer..]);
            let rows: Vec<String> = view
                .stages
                .iter()
                .filter(|row| from_here.iter().any(|name| is_row_of(&row.name, name)))
                .map(|row| row.name.clone())
                .collect();
            live.store.restart_and_resume(&rows, &from_here)
        })
    }

    /// Sets the model the remaining stages of a run use.
    pub fn set_model(&self, run_id: &str, model: &str) -> anyhow::Result<()> {
        let _admission = lock(&self.start_guard);
        let live = self.live_or_load(run_id)?;
        live.store.set_model(model)
    }

    /// Cancels the live sessions of a run without ending the run; how many were cancelled.
    pub fn cancel_sessions(&self, run_id: &str) -> anyhow::Result<usize> {
        let live = self.live_or_load(run_id)?;
        Ok(self.cancel_live_sessions(&live))
    }

    fn cancel_live_sessions(&self, live: &LiveRun) -> usize {
        let sessions = live.control.live_sessions();
        for session_id in &sessions {
            if let Err(error) = self.deps.sessions.cancel(session_id) {
                tracing::warn!(session = %session_id, %error, "session not cancelled");
            }
        }
        sessions.len()
    }

    /// Skips `stage` and its unfinished rows, and resumes the run.
    pub fn skip(self: &Arc<Self>, run_id: &str, stage: &str) -> anyhow::Result<()> {
        self.with_paused_run(run_id, |live| {
            let rows: Vec<String> = live
                .store
                .view()
                .stages
                .iter()
                .filter(|row| is_row_of(&row.name, stage))
                .filter(|row| !row.status.is_settled())
                .map(|row| row.name.clone())
                .collect();
            if rows.is_empty() {
                return Err(not_found(format!("stage `{stage}` has nothing to skip")));
            }
            live.store
                .skip_and_resume(&rows, NativeReason::SkippedByUser.as_str())
        })
    }

    /// The preamble of a verb that changes a paused run: `change` edits its rows, then it executes again.
    fn with_paused_run(
        self: &Arc<Self>,
        run_id: &str,
        change: impl FnOnce(&LiveRun) -> anyhow::Result<()>,
    ) -> anyhow::Result<()> {
        let _admission = lock(&self.start_guard);
        self.require_running()?;
        let live = self.live_or_load(run_id)?;
        self.require_paused(&live, run_id)?;
        change(&live)?;
        self.spawn(live)
    }

    /// Paused and idle: a sibling stage still executing blocks the change before it touches a row.
    fn require_paused(&self, live: &LiveRun, run_id: &str) -> anyhow::Result<()> {
        if live.store.status() != RunStatus::Paused {
            return Err(conflict(format!("run {run_id} is not paused")));
        }
        if self.deps.lock.is_busy(&run_lock_key(run_id)) {
            return Err(conflict(format!("run {run_id} is still executing")));
        }
        Ok(())
    }

    /// Approves the gate the run waits at; the run goes on from there.
    pub fn approve(self: &Arc<Self>, run_id: &str, stage: &str) -> anyhow::Result<()> {
        let _admission = lock(&self.start_guard);
        self.require_running()?;
        let live = self.live_or_load(run_id)?;
        let view = live.store.view();
        if !view.status.is_terminal() && view.pending_gate.as_deref() != Some(stage) {
            return Err(conflict(format!("run {run_id} does not wait at `{stage}`")));
        }
        if self.deps.lock.is_busy(&run_lock_key(run_id)) {
            live.store.approve_gate(stage)?;
            live.control.wake();
            return Ok(());
        }
        live.store.approve_and_resume(stage)?;
        self.spawn(live)
    }

    /// Drops, in one batch, the heavy detail of the final runs that ended over `gateway.detail_retention_days` ago (`0`: none) and the legacy import texts of that age; their summary rows stay. Returns the larger of the two counts.
    pub fn purge_old_details(&self) -> usize {
        let Ok(database) = self.deps.database() else {
            return 0;
        };
        let Some(cutoff) = aidp_gateway_base::retention::detail_cutoff() else {
            return 0;
        };
        let cutoff = cutoff.timestamp_millis();
        let legacy = match run::purge_legacy_documents(&database, cutoff, SESSION_PURGE_BATCH) {
            Ok(0) => 0,
            Ok(count) => {
                tracing::info!("purged {count} old legacy import document(s)");
                count
            }
            Err(error) => {
                tracing::warn!("old legacy import documents not purged: {error:#}");
                0
            }
        };
        let runs = match run::purge_details(&database, cutoff, SESSION_PURGE_BATCH) {
            Ok(purged) => {
                for run in &purged {
                    aidp_gateway_base::purge_paths::remove_dir(
                        &std::path::Path::new(&run.run_dir).join(AGENT_JOBS_DIR),
                        AGENT_JOBS_DIR,
                        true,
                    );
                }
                if !purged.is_empty() {
                    tracing::info!("purged the detail of {} old run(s)", purged.len());
                }
                purged.len()
            }
            Err(error) => {
                tracing::warn!("old run detail not purged: {error:#}");
                0
            }
        };
        legacy.max(runs)
    }

    /// Resumes the runs that were executing when the daemon stopped. Call once at daemon start.
    pub fn resume_all(self: &Arc<Self>) -> usize {
        let _admission = lock(&self.start_guard);
        if self.require_running().is_err() {
            return 0;
        }
        recovery::resume_all(self)
    }

    /// The pending agent jobs of an external run, oldest first.
    pub fn agent_jobs(&self, run_id: &str) -> Vec<AgentJobSummary> {
        let Some(live) = self.run_with_agent_jobs(run_id) else {
            return Vec::new();
        };
        live.open_board()
            .and_then(|board| board.summaries(aidp_gateway_base::time::now_ms()))
            .map_err(|error| tracing::warn!(run = run_id, "agent jobs not read: {error:#}"))
            .unwrap_or_default()
    }

    /// The external run `run_id`; a failure other than "no such run" or "purged" is logged.
    fn run_with_agent_jobs(&self, run_id: &str) -> Option<Arc<LiveRun>> {
        self.live_or_load(run_id)
            .map_err(|error| {
                let expected = matches!(
                    error.downcast_ref::<DomainError>(),
                    Some(DomainError::NotFound(_) | DomainError::Conflict(_))
                );
                if !expected {
                    tracing::warn!(run = run_id, "agent jobs not read: {error:#}");
                }
            })
            .ok()
            .filter(|live| live.uses_external_agents())
    }

    /// Gives the job to a host for a lease.
    pub fn claim_agent_job(
        &self,
        run_id: &str,
        job_id: &str,
        request: &AgentClaimRequest,
    ) -> anyhow::Result<AgentClaim> {
        let live = self.external_run(run_id, job_id)?;
        let claim = live
            .open_board()?
            .claim(job_id, request, aidp_gateway_base::time::now_ms())?;
        live.control.wake();
        Ok(claim)
    }

    /// Renews the lease of a claimed job.
    pub fn heartbeat_agent_job(
        &self,
        run_id: &str,
        job_id: &str,
        request: &AgentHeartbeatRequest,
    ) -> anyhow::Result<AgentHeartbeat> {
        let live = self.external_run(run_id, job_id)?;
        let beat = live.open_board()?.heartbeat(
            job_id,
            &request.claim_token,
            aidp_gateway_base::time::now_ms(),
        )?;
        live.control.wake();
        Ok(beat)
    }

    /// Judges the result a host posted and wakes the run thread waiting for it.
    pub fn finish_agent_job(
        &self,
        run_id: &str,
        job_id: &str,
        result: &AgentJobResult,
    ) -> anyhow::Result<AgentJobAck> {
        let live = self.external_run(run_id, job_id)?;
        let ack = live
            .open_board()?
            .deliver(job_id, result, aidp_gateway_base::time::now_ms())?;
        live.control.wake();
        Ok(ack)
    }

    /// True while a host holds a lease on an agent job of the run.
    pub fn has_claimed_agent_job(&self, run_id: &str) -> bool {
        self.run_with_agent_jobs(run_id).is_some_and(|live| {
            live.open_board()
                .map(|board| board.has_claimed())
                .map_err(|error| tracing::warn!(run = run_id, "agent jobs not read: {error:#}"))
                .unwrap_or(false)
        })
    }

    /// True when a host, not the gateway, launches the agent sessions of the run.
    pub fn uses_external_agents(&self, run_id: &str) -> bool {
        self.get(run_id)
            .is_some_and(|view| view.request.agent_executor == AgentExecutor::External)
    }

    /// The run named by `run_id` when it uses external agents and `job_id` belongs to it.
    fn external_run(&self, run_id: &str, job_id: &str) -> anyhow::Result<Arc<LiveRun>> {
        let live = self.live_or_load(run_id)?;
        if !live.uses_external_agents() {
            return Err(conflict("the run does not use external agents".to_string()));
        }
        match agent_board::parse_job_id(job_id) {
            Some((owner, _)) if owner == run_id => Ok(live),
            _ => Err(not_found(format!("{ERROR_FOREIGN_JOB} `{job_id}`"))),
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/native_runs_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "../../tests/unit/native_shutdown_relay_tests.rs"]
mod shutdown_relay_tests;
