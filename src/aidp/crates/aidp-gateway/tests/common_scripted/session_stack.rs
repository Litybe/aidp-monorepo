use std::sync::Arc;
use std::time::{Duration, Instant};

use aidp_agents::ProvidersConfig;
use aidp_core::process_runner::ProcessRunner;
use aidp_gateway::bus::Bus;
use aidp_gateway::models::enums::SessionStatus;
use aidp_gateway::projects::Projects;
use aidp_gateway::sessions::{Launch, SessionManager, SessionRecord, StartRequest};
use aidp_testkit::{fixtures, EnvGuard, TempWorkspace};

const STATE_DIRECTORY: &str = "state";
const PROJECT_DIRECTORY: &str = "project";
const HOME_DIRECTORY: &str = "home";
const SKILL_ROOT_ENV: &str = "AIDP_SKILL_ROOT";
const VAULT_ENV: &str = "AIDP_VAULT";
const HOME_ENV: &str = "HOME";
const USERPROFILE_ENV: &str = "USERPROFILE";
const VAULT_DISABLED: &str = "off";
const PROMPT_ENGINE: &str = "prompt";
const WAIT: Duration = Duration::from_secs(10);
const POLL: Duration = Duration::from_millis(10);

/// A session manager over an injected process runner, in a hermetic workspace.
pub struct SessionStack {
    pub manager: Arc<SessionManager>,
    pub bus: Arc<Bus>,
    pub project_id: String,
    _workspace: TempWorkspace,
    _environment: EnvGuard,
}

impl SessionStack {
    pub fn new(tag: &str, runner: Arc<dyn ProcessRunner>, providers: Option<&str>) -> Self {
        let workspace = TempWorkspace::new(tag);
        let state_directory = workspace.child(STATE_DIRECTORY);
        let project_directory = workspace.child(PROJECT_DIRECTORY);
        let home = workspace.child(HOME_DIRECTORY);
        for directory in [&state_directory, &project_directory, &home] {
            std::fs::create_dir_all(directory).unwrap();
        }
        let skill = fixtures::skill_root();
        let environment = EnvGuard::with(&[
            (SKILL_ROOT_ENV, Some(skill.to_str().unwrap())),
            (VAULT_ENV, Some(VAULT_DISABLED)),
            (HOME_ENV, Some(home.to_str().unwrap())),
            (USERPROFILE_ENV, Some(home.to_str().unwrap())),
        ]);
        let projects = Arc::new(Projects::load(&state_directory));
        let project = projects.add(project_directory.to_str().unwrap());
        let bus = Arc::new(Bus::new());
        let mut manager =
            SessionManager::load_with_runner(&state_directory, bus.clone(), projects, runner);
        if let Some(providers) = providers {
            let config: ProvidersConfig = serde_json::from_str(providers).unwrap();
            manager = manager.with_providers_config(config);
        }
        Self {
            manager,
            bus,
            project_id: project.id,
            _workspace: workspace,
            _environment: environment,
        }
    }

    /// A prompt session request for `prompt`, interactive when `keep_open`.
    pub fn request(&self, prompt: &str, keep_open: bool) -> StartRequest {
        StartRequest {
            project_id: self.project_id.clone(),
            engine: Some(PROMPT_ENGINE.to_string()),
            prompt: Some(prompt.to_string()),
            auto_close: Some(!keep_open),
            ..StartRequest::default()
        }
    }

    pub fn start(&self, request: StartRequest) -> SessionRecord {
        let Launch::Started(record) = self.manager.start(request).expect("session starts") else {
            panic!("session must start at once");
        };
        *record
    }

    /// Polls `condition` against the stored session until it holds.
    pub fn wait_for(&self, id: &str, what: &str, condition: impl Fn(&SessionRecord) -> bool) {
        let deadline = Instant::now() + WAIT;
        loop {
            if self
                .manager
                .get(id)
                .is_some_and(|record| condition(&record))
            {
                return;
            }
            assert!(Instant::now() < deadline, "timed out waiting for {what}");
            std::thread::sleep(POLL);
        }
    }

    pub fn wait_until_ended(&self, id: &str) -> SessionRecord {
        self.wait_for(id, "the session to end", |record| {
            record.status != SessionStatus::Running
        });
        self.manager.get(id).unwrap()
    }
}
