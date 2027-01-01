//! `POST /api/worktrees/ensure` and `/remove` over an in-memory git.

use aidp_core::host_runner::{install, RunnerGuard};
use aidp_gateway::http::{serve_on, HttpConfig, ServeHandle};
use aidp_gateway::models::ticket_terminal_response::TicketTerminalResponse;
use aidp_gateway::models::worktree_ensure_response::WorktreeEnsureResponse;
use aidp_gateway::models::worktree_key_request::WorktreeKeyRequest;
use aidp_gateway::models::worktree_remove_response::WorktreeRemoveResponse;
use aidp_gateway::projects::Projects;
use aidp_gateway::worktrees::WIP_REF_PREFIX;
use aidp_testkit::{EnvGuard, FakeGit, TempWorkspace};
use aidp_tickets::model::{Autopilot, IssueType, Priority, Source, Status, Ticket};
use aidp_tickets::store::TicketStore;
use std::fs;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const API_BASE: &str = "/api";
const WORKTREES_PREFIX: &str = "/worktrees";
const ENSURE_SEGMENT: &str = "ensure";
const REMOVE_SEGMENT: &str = "remove";
const VAULT_ENV: &str = "AIDP_VAULT";
const PIPELINES_DIR: &str = "Pipelines";
const DEFAULTS_SEEDED_FILE: &str = ".defaults-seeded";
const PROJECT_DIR: &str = "svc";
const FIRST_KEY: &str = "LOC-1";
const SECOND_KEY: &str = "LOC-2";
const MISSING_KEY: &str = "LOC-9";
const HOOK_TOKEN: &str = "hook-secret";
const UI_TOKEN: &str = "ui-secret";
const AIDP_DIR: &str = ".aidp";
const FLOW_CONFIG_FILE: &str = "flow.json";
const LOCAL_FILE: &str = "local.json";
const LOCAL_CONTENT: &str = "{}";
const CAP_ONE_CONFIG: &str = r#"{"caps":{"worktrees":1}}"#;
const CAP_REASON: &str = "worktree_cap";
const DIRTY_FILE: &str = "unsaved.txt";
const DIRTY_CONTENT: &str = "work in progress";
const README_FILE: &str = "README.md";
const STATUS_NOT_FOUND: u16 = 404;
const BASE_REF: &str = "refs/remotes/origin/master";
const SHA_LEN: usize = 40;

/// A repository with one commit on `master` and an `origin/master` ref.
fn seed_project(git: &FakeGit, root: &Path) -> PathBuf {
    let project = root.join(PROJECT_DIR);
    git.seed(&project, None, "master", &[(README_FILE, "seed")]);
    git.run(&project, &["update-ref", BASE_REF, "HEAD"])
        .unwrap();
    project
}

/// A local ticket filed under `service`.
fn ticket(key: &str, service: &str) -> Ticket {
    let now = chrono::Utc::now();
    Ticket {
        key: key.to_string(),
        source: Source::Local,
        r#type: IssueType::Task,
        summary: "sample".to_string(),
        status: Status::Todo,
        priority: Priority::Medium,
        priority_rank: 0,
        service: service.to_string(),
        template: None,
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
        autopilot: Autopilot::default(),
        tags: Vec::new(),
    }
}

/// One daemon over a seeded vault, project and tickets.
struct Fixture {
    _vault: TempWorkspace,
    _state: TempWorkspace,
    _repos: TempWorkspace,
    _env: EnvGuard,
    _runner: RunnerGuard,
    git: FakeGit,
    _home: Option<TempWorkspace>,
    project: PathBuf,
    handle: Option<ServeHandle>,
    port: u16,
}

impl Fixture {
    fn start(cap_config: Option<&str>) -> Fixture {
        let home = TempWorkspace::new("gw-wt-home");
        let mut fixture = Fixture::start_in_home(cap_config, home.path());
        fixture._home = Some(home);
        fixture
    }

    fn start_in_home(cap_config: Option<&str>, home: &Path) -> Fixture {
        let vault = TempWorkspace::new("gw-wt-vault");
        let state = TempWorkspace::new("gw-wt-state");
        let repos = TempWorkspace::new("gw-wt-repos");
        let home_text = home.to_str().unwrap();
        let env = EnvGuard::with(&[
            (VAULT_ENV, Some(vault.path().to_str().unwrap())),
            ("HOME", Some(home_text)),
            ("USERPROFILE", Some(home_text)),
        ]);
        let git = FakeGit::new();
        let runner = install(Arc::new(git.clone()));
        let project = seed_project(&git, repos.path());
        if let Some(config) = cap_config {
            let config_dir = project.join(AIDP_DIR);
            fs::create_dir_all(&config_dir).unwrap();
            fs::write(config_dir.join(FLOW_CONFIG_FILE), config).unwrap();
        }
        aidp_tickets::testing::bind_state_dir(vault.path(), state.path());
        let registered = Projects::load(state.path()).add(project.to_str().unwrap());
        fs::create_dir_all(vault.path().join(PIPELINES_DIR).join(&registered.name)).unwrap();
        let store = TicketStore::open(vault.path()).unwrap();
        for key in [FIRST_KEY, SECOND_KEY] {
            let mut sample = ticket(key, &registered.name);
            store
                .save(&mut sample, "", &serde_yaml::Mapping::new())
                .unwrap();
        }
        fs::write(state.path().join(DEFAULTS_SEEDED_FILE), "").unwrap();
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let config = HttpConfig {
            state_dir: state.path().to_path_buf(),
            vault_root: vault.path().to_path_buf(),
            hook_token: HOOK_TOKEN.to_string(),
            ui_token: UI_TOKEN.to_string(),
            read_only: false,
            allowed_origins: vec![],
        };
        let handle = serve_on(listener, config).unwrap();
        Fixture {
            _vault: vault,
            _state: state,
            _repos: repos,
            _env: env,
            _runner: runner,
            git,
            _home: None,
            project,
            handle: Some(handle),
            port,
        }
    }

    fn url(&self, segment: &str) -> String {
        format!(
            "http://127.0.0.1:{}{API_BASE}{WORKTREES_PREFIX}/{segment}",
            self.port
        )
    }

    fn post(&self, segment: &str, key: &str) -> ureq::Response {
        let body = WorktreeKeyRequest {
            key: key.to_string(),
        };
        ureq::post(&self.url(segment))
            .send_json(serde_json::to_value(body).unwrap())
            .unwrap_or_else(|error| error.into_response().unwrap())
    }

    fn ensure(&self, key: &str) -> WorktreeEnsureResponse {
        self.post(ENSURE_SEGMENT, key).into_json().unwrap()
    }

    fn remove(&self, key: &str) -> WorktreeRemoveResponse {
        self.post(REMOVE_SEGMENT, key).into_json().unwrap()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        if let Some(handle) = self.handle.take() {
            handle.stop();
        }
    }
}

/// A first ensure creates the worktree on disk and reports its base commit.
#[test]
fn ensure_creates_the_worktree() {
    let fixture = Fixture::start(None);

    let response = fixture.ensure(FIRST_KEY);

    let path = PathBuf::from(response.path.expect("path"));
    assert!(path.join(README_FILE).exists());
    assert!(!response.reused);
    assert!(!response.waiting_external);
    assert_eq!(response.base_sha.expect("base sha").len(), SHA_LEN);
}

/// A first ensure copies the local agent settings and the `.aidp/*.json` files into the worktree.
#[test]
fn ensure_copies_the_default_local_files() {
    let fixture = Fixture::start(None);
    let settings = fixture.project.join(".claude").join("settings.local.json");
    fs::create_dir_all(settings.parent().unwrap()).unwrap();
    fs::write(&settings, "{\"copied\":true}").unwrap();
    let aidp_dir = fixture.project.join(AIDP_DIR);
    fs::create_dir_all(&aidp_dir).unwrap();
    fs::write(aidp_dir.join("local.json"), "{}").unwrap();
    fs::write(aidp_dir.join("local.txt"), "skipped").unwrap();

    let path = PathBuf::from(fixture.ensure(FIRST_KEY).path.expect("path"));

    let copied = path.join(".claude").join("settings.local.json");
    assert_eq!(fs::read_to_string(copied).unwrap(), "{\"copied\":true}");
    assert!(path.join(AIDP_DIR).join("local.json").is_file());
    assert!(!path.join(AIDP_DIR).join("local.txt").exists());
}

/// A second ensure of the same ticket reuses the worktree and keeps the path.
#[test]
fn ensure_reuses_an_existing_worktree() {
    let fixture = Fixture::start(None);
    let first = fixture.ensure(FIRST_KEY);

    let second = fixture.ensure(FIRST_KEY);

    assert!(second.reused);
    assert_eq!(second.path, first.path);
}

/// Past the project cap a new ticket waits, while the held ticket still reuses its worktree.
#[test]
fn ensure_waits_when_the_cap_is_reached() {
    let fixture = Fixture::start(Some(CAP_ONE_CONFIG));
    fixture.ensure(FIRST_KEY);

    let blocked = fixture.ensure(SECOND_KEY);
    let reused = fixture.ensure(FIRST_KEY);

    assert!(blocked.waiting_external);
    assert_eq!(blocked.reason.as_deref(), Some(CAP_REASON));
    assert_eq!(blocked.path, None);
    assert!(reused.reused);
    assert!(!reused.waiting_external);
}

/// An unknown ticket is a 404.
#[test]
fn ensure_of_an_unknown_ticket_is_not_found() {
    let fixture = Fixture::start(None);

    let response = fixture.post(ENSURE_SEGMENT, MISSING_KEY);

    assert_eq!(response.status(), STATUS_NOT_FOUND);
}

/// Remove refuses a dirty worktree with 409 and keeps it without creating a WIP ref.
#[test]
fn remove_refuses_dirty_worktree_and_keeps_it() {
    let fixture = Fixture::start(None);
    let path = PathBuf::from(fixture.ensure(FIRST_KEY).path.unwrap());
    fs::write(path.join(DIRTY_FILE), DIRTY_CONTENT).unwrap();

    let response = fixture.post(REMOVE_SEGMENT, FIRST_KEY);

    assert_eq!(response.status(), 409);
    assert!(path.exists());
    assert!(fixture
        .git
        .run(&fixture.project, &["for-each-ref", WIP_REF_PREFIX])
        .unwrap()
        .is_empty());
}

/// Removing a ticket with no worktree reports nothing removed.
#[test]
fn remove_without_a_worktree_reports_not_removed() {
    let fixture = Fixture::start(None);

    let response = fixture.remove(FIRST_KEY);

    assert!(!response.removed);
    assert_eq!(response.salvaged_ref, None);
}

/// The terminal route creates the worktree without opening a console.
#[test]
fn terminal_route_ensures_the_worktree() {
    let fixture = Fixture::start(None);
    let url = format!(
        "http://127.0.0.1:{}{API_BASE}/tickets/{FIRST_KEY}/terminal",
        fixture.port
    );

    let response: TicketTerminalResponse = ureq::post(&url)
        .send_json(serde_json::json!({}))
        .unwrap()
        .into_json()
        .unwrap();

    assert!(response.created);
    assert!(!response.opened);
    assert_eq!(response.branch, format!("feat/{FIRST_KEY}"));
    assert!(PathBuf::from(response.path).join(README_FILE).exists());
}

/// A relaunch finishes a preparation that stopped before the local files were copied.
#[test]
fn terminal_route_restores_the_local_files_of_an_existing_worktree() {
    let fixture = Fixture::start(None);
    let local = Path::new(AIDP_DIR).join(LOCAL_FILE);
    fs::create_dir_all(fixture.project.join(AIDP_DIR)).unwrap();
    fs::write(fixture.project.join(&local), LOCAL_CONTENT).unwrap();
    let url = format!(
        "http://127.0.0.1:{}{API_BASE}/tickets/{FIRST_KEY}/terminal",
        fixture.port
    );
    let open = || -> TicketTerminalResponse {
        ureq::post(&url)
            .send_json(serde_json::json!({}))
            .unwrap()
            .into_json()
            .unwrap()
    };
    let copied = PathBuf::from(open().path).join(&local);
    fs::remove_file(&copied).unwrap();

    let response = open();

    assert!(!response.created);
    assert_eq!(fs::read_to_string(&copied).unwrap(), LOCAL_CONTENT);
}

/// Branch listing and branch worktree creation over an in-memory repository.
/// `zeta` is ahead of master: the sweep at daemon start deletes merged branches.
#[test]
fn branches_and_branch_worktree_create() {
    let fixture = Fixture::start(None);
    let git = |args: &[&str]| fixture.git.run(&fixture.project, args).unwrap();
    let ahead = git(&["commit-tree", "HEAD", "-p", "HEAD", "-m", "zeta"]);
    git(&["update-ref", "refs/heads/zeta", ahead.trim()]);
    let origin = format!("http://127.0.0.1:{}{API_BASE}", fixture.port);
    let project = fixture.project.to_str().unwrap();

    let listing: serde_json::Value = ureq::get(&format!("{origin}/git/branches"))
        .query("path", project)
        .call()
        .unwrap()
        .into_json()
        .unwrap();
    assert_eq!(listing["isRepo"], true);
    assert_eq!(listing["current"], "master");
    assert_eq!(listing["branches"], serde_json::json!(["master", "zeta"]));

    let outside = fixture._repos.path().to_str().unwrap();
    let none: serde_json::Value = ureq::get(&format!("{origin}/git/branches"))
        .query("path", outside)
        .call()
        .unwrap()
        .into_json()
        .unwrap();
    assert_eq!(none["isRepo"], false);

    let create = |branch: &str| {
        ureq::post(&format!("{origin}/worktrees/create"))
            .send_json(serde_json::json!({"path": project, "branch": branch, "base": null}))
            .unwrap_or_else(|error| error.into_response().unwrap())
    };
    let created: serde_json::Value = create("feat/x").into_json().unwrap();
    let path = PathBuf::from(created["path"].as_str().unwrap());
    assert!(path.ends_with(".claude/worktrees/feat-x"));
    assert!(path.join(README_FILE).exists());
    let again: serde_json::Value = create("feat/x").into_json().unwrap();
    assert_eq!(again, created);
    let existing: serde_json::Value = create("zeta").into_json().unwrap();
    assert!(PathBuf::from(existing["path"].as_str().unwrap()).exists());
    assert_eq!(create("bad..name").status(), 400);
}

/// A default provider that does not resolve is a config error, never another worktree directory.
#[test]
fn branch_worktree_create_surfaces_an_unresolvable_default_provider() {
    let home = TempWorkspace::new("gw-wt-home");
    fs::create_dir_all(home.path().join(AIDP_DIR)).unwrap();
    fs::write(
        home.path().join(AIDP_DIR).join("config.json"),
        r#"{"providers":{"default":"fake"}}"#,
    )
    .unwrap();
    let fixture = Fixture::start_in_home(None, home.path());
    let response = ureq::post(&format!(
        "http://127.0.0.1:{}{API_BASE}/worktrees/create",
        fixture.port
    ))
    .send_json(
        serde_json::json!({"path": fixture.project.to_str().unwrap(), "branch": "feat/x", "base": null}),
    )
    .unwrap_or_else(|error| error.into_response().unwrap());
    assert_eq!(response.status(), 503);
    assert!(!fixture.project.join(AIDP_DIR).join("worktrees").exists());
    assert!(!fixture.project.join(".claude").join("worktrees").exists());
}
