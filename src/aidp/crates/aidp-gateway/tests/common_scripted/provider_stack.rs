//! A session manager over a scripted runner, set up for one CLI provider.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use aidp_agents::ProvidersConfig;
use aidp_gateway_base::bus::Bus;
use aidp_gateway_base::models::enums::session_status::SessionStatus;
use aidp_gateway_base::models::{
    launch::Launch, session_record::SessionRecord, start_request::StartRequest,
};
use aidp_gateway_sessions::projects::Projects;
use aidp_gateway_sessions::sessions::SessionManager;
use aidp_testkit::scripted_runner::ScriptedRunner;
use aidp_testkit::wait::holds_within;
use aidp_testkit::{env_guard::EnvGuard, fixtures, temp_workspace::TempWorkspace};

const AUTONOMOUS_ENV: &str = "AIDP_AUTONOMOUS";
const AUTONOMOUS_ENABLED: &str = "1";
const MODEL_TIER: &str = "sonnet";
const PERMISSION_MODE: &str = "bypass";
const PROMPT_ENGINE: &str = "prompt";
const STATE_DIRECTORY: &str = "state";
const PROJECT_DIRECTORY: &str = "project";
const HOME_DIRECTORY: &str = "home";
const SKILL_ROOT_ENV: &str = "AIDP_SKILL_ROOT";
const VAULT_ENV: &str = "AIDP_VAULT";
const HOME_ENV: &str = "HOME";
const USERPROFILE_ENV: &str = "USERPROFILE";
const VAULT_DISABLED: &str = "off";
const WAIT: Duration = Duration::from_secs(5);

/// What tells one CLI provider from another in these launches.
pub struct ScriptedCli {
    pub provider: &'static str,
    pub binary_env: &'static str,
    pub binary: &'static str,
    pub prompt: &'static str,
}

pub struct Stack {
    pub manager: Arc<SessionManager>,
    pub runner: Arc<ScriptedRunner>,
    pub binary: PathBuf,
    project_id: String,
    cli: &'static ScriptedCli,
    _workspace: TempWorkspace,
    _environment: EnvGuard,
}

impl Stack {
    pub fn new(
        cli: &'static ScriptedCli,
        tag: &str,
        providers: &str,
        runner: ScriptedRunner,
    ) -> Self {
        let workspace = TempWorkspace::new(tag);
        let state_directory = workspace.child(STATE_DIRECTORY);
        let project_directory = workspace.child(PROJECT_DIRECTORY);
        let home = workspace.child(HOME_DIRECTORY);
        for directory in [&state_directory, &project_directory, &home] {
            std::fs::create_dir_all(directory).unwrap();
        }
        let binary = workspace.child(cli.binary);
        std::fs::write(&binary, "").unwrap();
        let skill = fixtures::skill_root();
        let environment = EnvGuard::with(&[
            (SKILL_ROOT_ENV, Some(skill.to_str().unwrap())),
            (VAULT_ENV, Some(VAULT_DISABLED)),
            (HOME_ENV, Some(home.to_str().unwrap())),
            (USERPROFILE_ENV, Some(home.to_str().unwrap())),
            (cli.binary_env, Some(binary.to_str().unwrap())),
        ]);
        let projects = Arc::new(Projects::load(&state_directory));
        let project = projects.add(project_directory.to_str().unwrap());
        let runner = Arc::new(runner);
        let config = ProvidersConfig::from_config_json(&serde_json::json!({
            "providers": serde_json::from_str::<serde_json::Value>(providers).unwrap()
        }))
        .unwrap();
        let manager = SessionManager::load_with_runner(
            &state_directory,
            Arc::new(Bus::new()),
            projects,
            runner.clone(),
        )
        .with_providers_config(config);
        Stack {
            manager,
            runner,
            binary,
            project_id: project.id,
            cli,
            _workspace: workspace,
            _environment: environment,
        }
    }

    pub fn request(&self) -> StartRequest {
        StartRequest {
            project_id: self.project_id.clone(),
            engine: Some(PROMPT_ENGINE.to_string()),
            prompt: Some(self.cli.prompt.to_string()),
            model: Some(MODEL_TIER.to_string()),
            provider: Some(self.cli.provider.to_string()),
            permission_mode: Some(PERMISSION_MODE.to_string()),
            ..StartRequest::default()
        }
    }

    pub fn autonomous_request(&self) -> StartRequest {
        StartRequest {
            env: BTreeMap::from([(AUTONOMOUS_ENV.to_string(), AUTONOMOUS_ENABLED.to_string())]),
            ..self.request()
        }
    }

    /// A native stage launch: run origin, `rag` project and spend cap.
    pub fn native_stage_request(&self) -> StartRequest {
        StartRequest {
            origin: Some(aidp_gateway_base::models::origin::Origin {
                kind: "run".to_string(),
                r#ref: Some("run-1".to_string()),
                label: Some("plan".to_string()),
            }),
            env: BTreeMap::from([("AIDP_RUN".to_string(), "run-1".to_string())]),
            rag_project: Some(PROJECT_DIRECTORY.to_string()),
            max_budget_usd: Some(5.0),
            ..self.request()
        }
    }

    pub fn wait_until(&self, id: &str, done: impl Fn(&SessionRecord) -> bool) -> SessionRecord {
        let mut last = None;
        let reached = holds_within(WAIT, || {
            let session = self.manager.get(id).expect("session is stored");
            let reached = done(&session);
            last = Some(session);
            reached
        });
        let session = last.expect("the session was read");
        assert!(reached, "timed out: {session:?}");
        session
    }

    pub fn run_request_to_end(&self, request: StartRequest) -> SessionRecord {
        let Launch::Started(record) = self.manager.start(request).unwrap() else {
            panic!("session must start");
        };
        self.wait_until(&record.id, |session| {
            session.status != SessionStatus::Running
        })
    }

    pub fn run_to_end(&self) -> SessionRecord {
        self.run_request_to_end(self.request())
    }

    pub fn event_kinds(&self, id: &str) -> Vec<String> {
        self.manager
            .events(id)
            .iter()
            .filter_map(|event| event["kind"].as_str().map(str::to_string))
            .collect()
    }
}
