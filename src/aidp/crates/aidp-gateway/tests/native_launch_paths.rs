//! Every daemon launch path creates a native run; the workflow engine stays a session.

use crate::native_runs::fake_provider;
use aidp_util::names::TEMPLATES_DIR;
#[path = "common_native/mcp_recording_provider.rs"]
mod mcp_recording_provider;
use mcp_recording_provider::McpRecordingProvider;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use aidp_agents::{ProviderEntry, ProvidersConfig};
use aidp_core::models::enums::run_status::RunStatus;
use aidp_core::process_runner::ProcessRunner;
use aidp_gateway::automations::AutomationEngine;
use aidp_gateway::dispatcher::Dispatcher;
use aidp_gateway_base::bus::Bus;
use aidp_gateway_base::models::constants::engine::{ENGINE_NATIVE, ENGINE_WORKFLOW};
use aidp_gateway_base::models::enums::agent_executor::AgentExecutor;
use aidp_gateway_base::models::enums::launched_run::LaunchedRun;
use aidp_gateway_base::models::native_run_view::NativeRunView;
use aidp_gateway_base::models::{budget_guard::AlwaysAllow, enums::session_state::SessionState};
use aidp_gateway_base::models::{launch::Launch, start_request::StartRequest};
use aidp_gateway_base::models::{local_lock::LocalLock, project_ref::ProjectRef};
use aidp_gateway_base::shutdown::Shutdown;
use aidp_gateway_flows::models::PipelineLaunch;
use aidp_gateway_flows::{
    flows::registry::{ManagerSessions, SessionPort},
    models::enums::SessionStart,
};
use aidp_gateway_runs::launcher::RunLauncher;
use aidp_gateway_runs::native_runs::{NativeDeps, NativeRunManager};
use aidp_gateway_sessions::projects::Projects;
use aidp_gateway_sessions::sessions::SessionManager;
use aidp_gateway_sessions::worktrees::worktree_path;
use aidp_provider_claude::claude_provider::CLAUDE_PROVIDER_ID;
use aidp_testkit::wait::wait_until;
use aidp_testkit::{
    env_guard::EnvGuard, fake_git::FakeGit, held_agent_runner::HeldAgentRunner,
    temp_workspace::TempWorkspace,
};
use aidp_tickets::model::{Autopilot, IssueType, Priority, Source, Status, Ticket};
use aidp_tickets::store::TicketStore;
use aidp_tickets::{lifecycle, models::enums::pr_state::PrState};
use fake_provider::{Behaviour, ScriptedProvider, PROVIDER_ID};
use serde_json::{json, Value};

const MCP_CONFIGURATION_ID: &str = "launch-paths";
const MCP_ENVIRONMENT_KEY: &str = "PRIVATE_MCP_VALUE";
const MCP_SECRET: &str = "runtime-only-private-value";

const TEMPLATE_SOURCE: &str = include_str!("fixtures/autonomy/launch_paths.yaml");
const TEMPLATE_ID: &str = "native-autonomous";
const TEMPLATE_EXTENSION: &str = "yaml";
const VAULT_ENV: &str = "AIDP_VAULT";
const HOME_ENV: &str = "HOME";
const PATH_ENV: &str = "PATH";
const USER_PROFILE_ENV: &str = "USERPROFILE";
const SKILL_ROOT_ENV: &str = "AIDP_SKILL_ROOT";
const CLAUDE_BIN_ENV: &str = "AIDP_CLAUDE_BIN";
const FEATURE_INPUT: &str = "feature";
const FEATURE_VALUE: &str = "launch-paths";
const AIDP_DIR: &str = ".aidp";
const CONFIG_FILE: &str = "config.json";
const PROVIDERS_KEY: &str = "providers";
const INDEX_NOTE_PREFIX: &str = "_";
const MODE_KEY: &str = "mode";
const ORIGINAL_README: &str = "original\n";
const README: &str = "README.md";
const ORIGIN_DIR: &str = "origin.git";
const TICKET_KEY: &str = "TEST-1";
const PR_DIR: &str = "pr";
const PR_FILE: &str = "pr.json";
const PR_URL: &str = "https://example.test/pull/7";
const PR_NUMBER: u64 = 7;
const PR_OPEN_STATE: &str = "OPEN";
const AUTOMATION_NAME: &str = "launch-paths";
const FLOW_KEY: &str = "FLOW-1";
const FLOW_STEP: &str = "develop";
const FLOW_INPUTS_FILE: &str = "flow-inputs.json";
const OUTPUT_RUN_ID: &str = "runId";
const OUTPUT_RUN_DIR: &str = "runDir";
const SESSION_STATE_DONE: &str = "done";
const SETTLE: Duration = Duration::from_secs(45);
const RUN_POLL: Duration = Duration::from_millis(10);
const STUB_SLEEP_SECONDS: u32 = 30;

struct Stack {
    mcp_provider: Arc<McpRecordingProvider>,
    launcher: Arc<RunLauncher>,
    sessions: Arc<SessionManager>,
    projects: Arc<Projects>,
    bus: Arc<Bus>,
    project_id: String,
    project_name: String,
    state_dir: PathBuf,
    vault: PathBuf,
    workspace: PathBuf,
    _root: TempWorkspace,
    _env: EnvGuard,
}

/// The canonical form of an existing directory, so two spellings of one path compare equal.
fn same_dir(path: &Path) -> PathBuf {
    aidp_util::paths::plain_path(&std::fs::canonicalize(path).expect("the directory exists"))
}

/// A stub `claude` that stays alive without doing anything.
fn stub_claude(directory: &Path) -> PathBuf {
    if cfg!(windows) {
        let binary = directory.join("claude.cmd");
        let script =
            format!("@echo off\r\nping -n {STUB_SLEEP_SECONDS} 127.0.0.1 >nul\r\nexit /b 0\r\n");
        std::fs::write(&binary, script).unwrap();
        return binary;
    }
    let binary = directory.join("claude");
    std::fs::write(
        &binary,
        format!("#!/bin/sh\nsleep {STUB_SLEEP_SECONDS}\nexit 0\n"),
    )
    .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&binary, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    binary
}

/// Writes the providers config the native executor reads from the home directory.
fn write_providers_config(home: &Path, config: &ProvidersConfig) {
    let directory = home.join(AIDP_DIR);
    std::fs::create_dir_all(&directory).unwrap();
    let body = json!({ PROVIDERS_KEY: config });
    std::fs::write(directory.join(CONFIG_FILE), body.to_string()).unwrap();
}

/// The in-process daemon: sessions, native manager and launcher over a fake provider.
fn build_stack(tag: &str) -> Stack {
    build_stack_behaving(tag, Behaviour::ok())
}

/// [`build_stack`] whose sessions all play `behaviour`.
fn build_stack_behaving(tag: &str, behaviour: Behaviour) -> Stack {
    let root = TempWorkspace::new(tag);
    let vault = root.child("vault");
    let home = root.child("home");
    let workspace = root.child("workspace");
    let state_dir = root.state_dir().to_path_buf();
    let skill_dir = root.child("skill");
    let bin_dir = root.child("bin");
    let templates_dir = skill_dir.join(TEMPLATES_DIR);
    for directory in [&vault, &home, &state_dir, &templates_dir, &bin_dir] {
        std::fs::create_dir_all(directory).unwrap();
    }
    std::fs::write(
        templates_dir.join(format!("{TEMPLATE_ID}.{TEMPLATE_EXTENSION}")),
        TEMPLATE_SOURCE,
    )
    .unwrap();
    let git = Arc::new(FakeGit::new());
    git.seed(
        &workspace,
        Some(&root.child(ORIGIN_DIR)),
        "main",
        &[(README, ORIGINAL_README)],
    );
    let claude = stub_claude(&bin_dir);
    // The claude provider also looks `claude` up on PATH: the stub must win over a missing or real one.
    let path = std::env::join_paths(
        std::iter::once(bin_dir.clone()).chain(std::env::split_paths(
            &std::env::var_os(PATH_ENV).unwrap_or_default(),
        )),
    )
    .unwrap();
    let env = EnvGuard::with(&[
        (PATH_ENV, Some(path.to_str().unwrap())),
        (VAULT_ENV, Some(vault.to_str().unwrap())),
        (HOME_ENV, Some(home.to_str().unwrap())),
        (USER_PROFILE_ENV, Some(home.to_str().unwrap())),
        (SKILL_ROOT_ENV, Some(skill_dir.to_str().unwrap())),
        (CLAUDE_BIN_ENV, Some(claude.to_str().unwrap())),
    ]);
    let projects = Arc::new(Projects::load(&state_dir));
    let project = projects.add(workspace.to_str().unwrap());
    let bus = Arc::new(Bus::new());
    let provider =
        McpRecordingProvider::new(ScriptedProvider::new(None, move |_| behaviour.clone()));
    let runner: Arc<dyn ProcessRunner> = Arc::new(HeldAgentRunner::new(FakeGit::clone(&git)));
    let config = ProvidersConfig {
        default: Some(PROVIDER_ID.to_string()),
        entries: BTreeMap::from([(PROVIDER_ID.to_string(), ProviderEntry::default())]),
        ..ProvidersConfig::default()
    };
    write_providers_config(&home, &config);
    let sessions =
        SessionManager::load_with_runner(&state_dir, bus.clone(), projects.clone(), runner)
            .with_provider(PROVIDER_ID, provider.clone())
            .with_providers_config(config);
    let mut deps = NativeDeps::new(
        sessions.clone(),
        projects.clone(),
        bus.clone(),
        Arc::new(AlwaysAllow),
        Arc::new(LocalLock::default()),
        &state_dir,
        Some(skill_dir),
    );
    deps.poll_interval = RUN_POLL;
    let launcher = Arc::new(RunLauncher::new(
        sessions.clone(),
        NativeRunManager::new(deps),
    ));
    Stack {
        mcp_provider: provider,
        launcher,
        sessions,
        projects,
        bus,
        project_id: project.id,
        project_name: project.name,
        state_dir,
        vault,
        workspace,
        _root: root,
        _env: env,
    }
}

impl Stack {
    /// A template launch of the fixture pipeline, with no engine named.
    fn template_request(&self) -> StartRequest {
        StartRequest {
            project_id: self.project_id.clone(),
            template_id: Some(TEMPLATE_ID.to_string()),
            inputs: Some(BTreeMap::from([(
                FEATURE_INPUT.to_string(),
                FEATURE_VALUE.to_string(),
            )])),
            ..StartRequest::default()
        }
    }

    /// The native run `run_id`, once it stopped executing.
    fn finish(&self, run_id: &str) -> NativeRunView {
        self.launcher
            .wait_for(run_id, SETTLE)
            .expect("the native run exists")
    }

    /// The parsed `run-state.json` of a native run.
    fn state_json(&self, view: &NativeRunView) -> Value {
        aidp_core::run::testing::stored_state_json(&view.run_dir, &view.run_id)
    }

    fn dispatcher(&self) -> Arc<Dispatcher> {
        Dispatcher::new_with_launcher(
            self.vault.clone(),
            self.sessions.clone(),
            self.launcher.clone(),
            self.projects.clone(),
            self.bus.clone(),
        )
    }

    fn automations(&self) -> Arc<AutomationEngine> {
        let engine = AutomationEngine::load(
            &self.state_dir,
            self.sessions.clone(),
            self.projects.clone(),
            self.bus.clone(),
        );
        engine.set_launcher(self.launcher.clone());
        engine
    }
}

/// The run id of a launch that must have become a native run.
fn native_run_id(launched: LaunchedRun) -> String {
    match launched {
        LaunchedRun::Native { run_id } => run_id,
        LaunchedRun::Session(launch) => {
            panic!("expected a native run, got session {}", launch.id())
        }
    }
}

/// A manual-priority todo ticket filed under `service`, using the fixture template.
fn seed_ticket(vault: &Path, service: &str) {
    let now = chrono::Utc::now();
    let mut ticket = Ticket {
        key: TICKET_KEY.to_string(),
        source: Source::Local,
        r#type: IssueType::Task,
        summary: "launch paths".to_string(),
        status: Status::Todo,
        priority: Priority::Medium,
        priority_rank: Priority::Medium.rank(),
        service: service.to_string(),
        template: Some(TEMPLATE_ID.to_string()),
        track: None,
        labels: Vec::new(),
        components: Vec::new(),
        epic: None,
        assignee: None,
        created: now,
        updated: now,
        github: None,
        route: None,
        flow: None,
        milestone: None,
        autopilot: Autopilot {
            manual_priority: Some(true),
            ..Autopilot::default()
        },
        tags: Vec::new(),
    };
    TicketStore::open(vault)
        .unwrap()
        .save(&mut ticket, "do the work", &serde_yaml::Mapping::new())
        .unwrap();
}

/// The stored ticket.
fn stored_ticket(vault: &Path) -> Ticket {
    TicketStore::open(vault).unwrap().get(TICKET_KEY).unwrap().0
}

/// Writes the pull request file a `pr` stage leaves in the run directory.
fn write_pr_file(run_dir: &Path) {
    let directory = run_dir.join(PR_DIR);
    std::fs::create_dir_all(&directory).unwrap();
    let body = json!({ "url": PR_URL, "number": PR_NUMBER, "state": PR_OPEN_STATE });
    std::fs::write(directory.join(PR_FILE), body.to_string()).unwrap();
}

/// File names, not directories or generated index notes, directly under `directory`.
fn file_names(directory: &Path) -> BTreeSet<String> {
    std::fs::read_dir(directory)
        .unwrap()
        .flatten()
        .filter(|entry| entry.path().is_file())
        .map(|entry| entry.file_name().to_string_lossy().to_string())
        .filter(|name| !name.starts_with(INDEX_NOTE_PREFIX))
        .collect()
}

#[test]
fn session_start_with_a_template_id_creates_a_native_run() {
    let stack = build_stack("launch-paths-session");

    let run_id = native_run_id(
        stack
            .launcher
            .launch(stack.template_request(), false)
            .unwrap(),
    );
    let view = stack.finish(&run_id);

    assert_eq!(view.status, RunStatus::Done);
    assert_eq!(stack.state_json(&view)[MODE_KEY], ENGINE_NATIVE);
    assert!(!view.autonomous);
}

#[test]
fn ticket_start_creates_a_native_run_and_follows_the_pull_request_to_done() {
    let stack = build_stack("launch-paths-ticket");
    seed_ticket(&stack.vault, &stack.project_name);
    let dispatcher = stack.dispatcher();

    let report = dispatcher.tick_local("test");

    assert_eq!(report["launched"], json!([TICKET_KEY]), "{report}");
    let started = stored_ticket(&stack.vault);
    assert_eq!(started.status, Status::InProgress);
    let run_id = started.autopilot.run_id.expect("the run id is recorded");
    let view = stack.finish(&run_id);
    assert_eq!(stack.state_json(&view)[MODE_KEY], ENGINE_NATIVE);
    let worktree = worktree_path(
        &stack.vault,
        &aidp_core::vault::repo_segment(&stack.workspace),
        TICKET_KEY,
    );
    assert_eq!(same_dir(&view.workspace), same_dir(&worktree));

    write_pr_file(&view.run_dir);
    dispatcher.tick("probe");
    assert_eq!(stored_ticket(&stack.vault).status, Status::InReview);

    let store = TicketStore::open(&stack.vault).unwrap();
    let (mut ticket, body, extra) = store.get(TICKET_KEY).unwrap();
    lifecycle::on_pr_state(&mut ticket, PrState::Merged).expect("a merge moves the ticket");
    store.save(&mut ticket, &body, &extra).unwrap();
    assert_eq!(stored_ticket(&stack.vault).status, Status::Done);
}

#[test]
fn a_live_native_run_of_the_dispatcher_holds_a_slot() {
    let stack = build_stack_behaving("launch-paths-slots", Behaviour::hang());
    seed_ticket(&stack.vault, &stack.project_name);
    let dispatcher = stack.dispatcher();
    dispatcher.tick_local("test");
    let run_id = stored_ticket(&stack.vault)
        .autopilot
        .run_id
        .expect("the run id is recorded");

    dispatcher.tick_local("again");

    let state = dispatcher.state_json();
    assert_eq!(state["slots"]["used"], json!(1), "{state}");
    assert_eq!(state["running"][0]["sessionId"], json!(run_id));
    assert_eq!(state["running"][0]["project"], json!(stack.project_name));
    stack.launcher.native().cancel(&run_id).unwrap();
}

#[test]
fn a_run_that_ended_before_a_restart_is_not_swept_as_an_orphan() {
    let stack = build_stack("launch-paths-restart");
    seed_ticket(&stack.vault, &stack.project_name);
    stack.dispatcher().tick_local("test");
    let run_id = stored_ticket(&stack.vault)
        .autopilot
        .run_id
        .expect("the run id is recorded");
    assert_eq!(stack.finish(&run_id).status, RunStatus::Done);

    stack.dispatcher().tick("restart");

    let ticket = stored_ticket(&stack.vault);
    assert_eq!(ticket.status, Status::Blocked);
    assert_eq!(ticket.autopilot.blocked_reason.as_deref(), Some("no-pr"));
}

#[test]
fn automation_trigger_creates_an_autonomous_native_run() {
    let stack = build_stack("launch-paths-automation");
    let engine = stack.automations();
    let automation = engine
        .upsert(json!({
            "name": AUTOMATION_NAME,
            "trigger": { "kind": "webhook" },
            "action": {
                "kind": "launch",
                "projectId": stack.project_id,
                "templateId": TEMPLATE_ID,
                "inputs": { FEATURE_INPUT: FEATURE_VALUE },
                "autonomous": true
            }
        }))
        .unwrap();

    let run = engine
        .run_automation(&automation.id, "test", json!({}))
        .unwrap();

    let run_id = run.session_id.expect("the native run id is recorded");
    let view = stack.finish(&run_id);
    assert_eq!(view.status, RunStatus::Done);
    assert!(view.autonomous);
}

#[test]
fn the_automation_run_of_a_native_run_is_closed_when_the_run_ends() {
    let stack = build_stack("launch-paths-automation-end");
    let engine = stack.automations();
    let shutdown = Arc::new(Shutdown::new());
    engine.start_threads(shutdown.clone());
    let automation = engine
        .upsert(json!({
            "name": AUTOMATION_NAME,
            "trigger": { "kind": "webhook" },
            "action": {
                "kind": "launch",
                "projectId": stack.project_id,
                "templateId": TEMPLATE_ID,
                "inputs": { FEATURE_INPUT: FEATURE_VALUE },
                "autonomous": true
            }
        }))
        .unwrap();

    let run = engine.handle_webhook(&automation.id, json!({})).unwrap();

    assert_eq!(run.status, "started");
    stack.finish(&run.session_id.expect("the native run id is recorded"));
    wait_until("the automation run to close", SETTLE, || {
        engine.list_runs(Some(&automation.id), 1)[0].status == "done"
    });
    shutdown.set();
}

#[test]
fn a_native_run_that_ended_while_the_daemon_was_stopped_is_closed_at_restart() {
    let stack = build_stack("launch-paths-automation-restart");
    let stopped = stack.automations();
    let automation = stopped
        .upsert(json!({
            "name": AUTOMATION_NAME,
            "trigger": { "kind": "webhook" },
            "action": {
                "kind": "launch",
                "projectId": stack.project_id,
                "templateId": TEMPLATE_ID,
                "inputs": { FEATURE_INPUT: FEATURE_VALUE },
                "autonomous": true
            }
        }))
        .unwrap();
    let run = stopped
        .run_automation(&automation.id, "test", json!({}))
        .unwrap();
    assert_eq!(run.status, "started");
    stack.finish(&run.session_id.expect("the native run id is recorded"));

    let restarted = stack.automations();

    assert_eq!(
        restarted.list_runs(Some(&automation.id), 1)[0].status,
        "done"
    );
}

#[test]
fn flow_pipeline_step_awaits_a_native_run_and_reads_its_outputs() {
    let stack = build_stack("launch-paths-flow");
    stack
        .sessions
        .mcp_configurations()
        .upsert(
            MCP_CONFIGURATION_ID.to_string(),
            aidp_agents::models::mcp_configuration::McpConfiguration {
                servers: Vec::new(),
                environment: BTreeMap::from([(
                    MCP_ENVIRONMENT_KEY.to_string(),
                    MCP_SECRET.to_string(),
                )]),
            },
        )
        .unwrap();
    let inputs_file = stack.state_dir.join(FLOW_INPUTS_FILE);
    std::fs::write(
        &inputs_file,
        json!({ FEATURE_INPUT: FEATURE_VALUE }).to_string(),
    )
    .unwrap();
    let port = ManagerSessions::new(
        stack.sessions.clone(),
        stack.projects.clone(),
        stack.launcher.clone(),
    );
    let launch = PipelineLaunch {
        key: FLOW_KEY.to_string(),
        ticket_key: FLOW_KEY.to_string(),
        provider: None,
        permission_mode: None,
        limits: aidp_gateway_base::models::mcp_launch_limits::McpLaunchLimits {
            strict_mcp_config: None,
            mcp_config_id: Some(MCP_CONFIGURATION_ID.to_string()),
            mcp_servers: None,
            denied_shell_commands: Vec::new(),
            denied_mcp_tools: BTreeMap::new(),
        },
        step: FLOW_STEP.to_string(),
        template: TEMPLATE_ID.to_string(),
        project: ProjectRef {
            id: stack.project_id.clone(),
            path: stack.workspace.clone(),
            repo: aidp_core::vault::repo_segment(&stack.workspace),
        },
        inputs_file,
        auto_approve_gates: None,
        autonomous: false,
        headless: false,
        engine: None,
        effort: None,
        agent_executor: AgentExecutor::Internal,
        project_checkout: false,
        flow: Default::default(),
        flow_mcp: Vec::new(),
    };

    let SessionStart::Started(run_id) = port.start(&launch).unwrap() else {
        panic!("the flow step must start");
    };

    let mut ended = None;
    wait_until("the flow step to end", SETTLE, || {
        match port.state(&run_id) {
            SessionState::Running => false,
            other => {
                ended = Some(other);
                true
            }
        }
    });
    let Some(SessionState::Ended {
        run_status,
        outputs,
    }) = ended
    else {
        panic!("the flow step must end");
    };
    assert_eq!(run_status.as_str(), SESSION_STATE_DONE);
    assert_eq!(outputs[OUTPUT_RUN_ID], json!(run_id));
    let view = stack.finish(&run_id);
    assert_eq!(
        view.request.limits.mcp_config_id.as_deref(),
        Some(MCP_CONFIGURATION_ID)
    );
    let snapshots = stack.mcp_provider.configurations();
    assert!(!snapshots.is_empty());
    for configuration in snapshots {
        assert_eq!(
            configuration.unwrap().environment[MCP_ENVIRONMENT_KEY],
            MCP_SECRET
        );
    }
    assert!(!serde_json::to_string(&view).unwrap().contains(MCP_SECRET));
    assert_private_value_absent(&stack.state_dir);
    assert_private_value_absent(&stack.vault);
    let worktree = worktree_path(
        &stack.vault,
        &aidp_core::vault::repo_segment(&stack.workspace),
        FLOW_KEY,
    );
    assert_eq!(
        same_dir(&view.workspace),
        same_dir(&worktree),
        "a flow step runs in the ticket worktree, never in the checkout"
    );
    assert_eq!(
        outputs[OUTPUT_RUN_DIR],
        json!(view.run_dir.to_string_lossy())
    );
}

#[test]
fn workflow_engine_stays_a_session_and_matches_the_native_artifact_names() {
    let stack = build_stack("launch-paths-workflow");
    let request = StartRequest {
        engine: Some(ENGINE_WORKFLOW.to_string()),
        provider: Some(CLAUDE_PROVIDER_ID.to_string()),
        ..stack.template_request()
    };

    let launched = stack.launcher.launch(request, false).unwrap();

    let LaunchedRun::Session(Launch::Started(record)) = launched else {
        panic!("the workflow engine must start a session");
    };
    assert_eq!(record.engine, ENGINE_WORKFLOW);
    let _ = stack.sessions.cancel(&record.id);

    let native_id = native_run_id(
        stack
            .launcher
            .launch(stack.template_request(), false)
            .unwrap(),
    );
    let native_view = stack.finish(&native_id);
    let template = stack
        .workspace
        .join(format!("{TEMPLATE_ID}.{TEMPLATE_EXTENSION}"));
    std::fs::write(&template, TEMPLATE_SOURCE).unwrap();
    let vault = aidp_core::vault::resolve_global();
    let workflow_state = aidp_core::run::init(
        &template,
        &stack.workspace,
        json!({ FEATURE_INPUT: FEATURE_VALUE }),
        vault.as_ref(),
    )
    .expect("workflow-mode init");

    let workflow_state_json: Value =
        aidp_core::run::testing::stored_state_json(&workflow_state.run_dir, &workflow_state.run_id);
    assert_ne!(workflow_state_json[MODE_KEY], ENGINE_NATIVE);
    assert_eq!(stack.state_json(&native_view)[MODE_KEY], ENGINE_NATIVE);
    let native_names = file_names(&native_view.run_dir);
    let workflow_names = file_names(&workflow_state.run_dir);
    let missing: Vec<_> = workflow_names.difference(&native_names).collect();
    assert!(
        missing.is_empty(),
        "artifacts lost in native mode: {missing:?}"
    );
}

fn assert_private_value_absent(directory: &Path) {
    for entry in std::fs::read_dir(directory).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            assert_private_value_absent(&path);
        } else {
            assert!(!std::fs::read(&path)
                .unwrap()
                .windows(MCP_SECRET.len())
                .any(|bytes| bytes == MCP_SECRET.as_bytes()));
        }
    }
}
