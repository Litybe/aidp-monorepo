//! `GET|PUT /api/settings/providers`, the routing preview and the cooldown reset on a really-started
//! daemon over a temporary home, and the reload of a running session manager by a `PUT`.

use aidp_gateway::bus::Bus;
use aidp_gateway::http::{serve_on, HttpConfig, ServeHandle};
use aidp_gateway::models::enums::SessionStatus;
use aidp_gateway::projects::Projects;
use aidp_gateway::provider_settings::replace;
use aidp_gateway::sessions::{Launch, SessionManager, StartRequest};
use aidp_testkit::scripted_runner::ScriptedRunner;
use aidp_testkit::{fixtures, EnvGuard, TempWorkspace};
use serde_json::{json, Value};
use std::fs;
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

const REQUEST_FIRST: &str = include_str!("fixtures/provider_settings/request_first.json");
const REQUEST_VALID: &str = include_str!("fixtures/provider_settings/request_valid.json");
const REQUEST_INVALID: &str = include_str!("fixtures/provider_settings/request_invalid.json");
const REQUEST_UNENFORCED: &str = include_str!("fixtures/provider_settings/request_unenforced.json");
const REQUEST_UNENFORCED_INVALID: &str =
    include_str!("fixtures/provider_settings/request_unenforced_invalid.json");
const EXISTING_CONFIG: &str = include_str!("fixtures/provider_settings/existing_config.json");
const COOLDOWNS: &str = include_str!("fixtures/provider_settings/cooldowns.json");
const CLAUDE_COMPLETED: &str = include_str!("fixtures/claude_session.jsonl");
const PROVIDERS_PATH: &str = "/api/settings/providers";
const PREVIEW_PATH: &str = "/api/settings/providers/route-preview";
const FREE_COOLDOWN_PATH: &str = "/api/settings/providers/free/cooldown";
const GHOST_COOLDOWN_PATH: &str = "/api/settings/providers/ghost/cooldown";
const EVENTS_PATH: &str = "/api/events/recent?limit=500";
const CLAUDE_MODELS_PATH: &str = "/api/providers/claude/models";
const GHOST_MODELS_PATH: &str = "/api/providers/ghost/models";
const OPUS: &str = "opus";
const HIGH_EFFORT: &str = "high";
const EVENT_SETTINGS_CHANGED: &str = "settings.changed";
const AIDP_DIRECTORY: &str = ".aidp";
const CONFIG_FILE: &str = "config.json";
const BACKUP_FILE: &str = "config.json.bak";
const COOLDOWNS_FILE: &str = "provider-cooldowns.json";
const DECISIONS_FILE: &str = "routing-decisions.jsonl";
const SECRET: &str = "sk-first-secret";
const STATUS_OK: u16 = 200;
const STATUS_BAD_REQUEST: u16 = 400;
const STATUS_FORBIDDEN: u16 = 403;
const STATUS_NOT_FOUND: u16 = 404;
const STATUS_CONFLICT: u16 = 409;
const HOME_ENV: &str = "HOME";
const USERPROFILE_ENV: &str = "USERPROFILE";
const VAULT_ENV: &str = "AIDP_VAULT";
const SKILL_ROOT_ENV: &str = "AIDP_SKILL_ROOT";
const VAULT_DISABLED: &str = "off";
const WAIT: Duration = Duration::from_secs(5);
const POLL: Duration = Duration::from_millis(20);

struct Daemon {
    _handle: ServeHandle,
    port: u16,
    home: PathBuf,
    state: PathBuf,
    _environment: EnvGuard,
}

impl Daemon {
    fn url(&self, path: &str) -> String {
        format!("http://127.0.0.1:{}{path}", self.port)
    }

    fn call(&self, result: Result<ureq::Response, ureq::Error>) -> (u16, Value) {
        match result {
            Ok(response) => (
                response.status(),
                response.into_json().unwrap_or(Value::Null),
            ),
            Err(ureq::Error::Status(code, response)) => {
                (code, response.into_json().unwrap_or(Value::Null))
            }
            Err(error) => panic!("request failed: {error}"),
        }
    }

    fn get(&self, path: &str) -> (u16, Value) {
        self.call(ureq::get(&self.url(path)).call())
    }

    fn put(&self, path: &str, body: &str) -> (u16, Value) {
        let body: Value = serde_json::from_str(body).unwrap();
        self.call(ureq::put(&self.url(path)).send_json(body))
    }

    fn post(&self, path: &str, body: Value) -> (u16, Value) {
        self.call(ureq::post(&self.url(path)).send_json(body))
    }

    fn delete(&self, path: &str) -> (u16, Value) {
        self.call(ureq::delete(&self.url(path)).call())
    }

    fn config_path(&self) -> PathBuf {
        self.home.join(AIDP_DIRECTORY).join(CONFIG_FILE)
    }

    fn config_text(&self) -> String {
        fs::read_to_string(self.config_path()).unwrap()
    }

    fn change_events(&self) -> Vec<Value> {
        let (_, events) = self.get(EVENTS_PATH);
        events
            .as_array()
            .unwrap()
            .iter()
            .filter(|event| event["type"] == EVENT_SETTINGS_CHANGED)
            .map(|event| event["data"].clone())
            .collect()
    }
}

struct Seed<'a> {
    config: Option<&'a str>,
    cooldowns: Option<&'a str>,
    read_only: bool,
}

fn boot(tag: &str, seed: Seed) -> Daemon {
    let workspace = Box::leak(Box::new(TempWorkspace::new(tag)));
    let home = workspace.child("home");
    let state = workspace.child("state");
    fs::create_dir_all(home.join(AIDP_DIRECTORY)).unwrap();
    fs::create_dir_all(&state).unwrap();
    if let Some(text) = seed.config {
        fs::write(home.join(AIDP_DIRECTORY).join(CONFIG_FILE), text).unwrap();
    }
    if let Some(text) = seed.cooldowns {
        fs::write(state.join(COOLDOWNS_FILE), text).unwrap();
    }
    let environment = EnvGuard::with(&[
        (HOME_ENV, Some(home.to_str().unwrap())),
        (USERPROFILE_ENV, Some(home.to_str().unwrap())),
        (VAULT_ENV, Some(VAULT_DISABLED)),
    ]);
    aidp_gateway::health::invalidate_provider_probe();
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let handle = serve_on(
        listener,
        HttpConfig {
            state_dir: state.clone(),
            vault_root: PathBuf::new(),
            hook_token: String::new(),
            ui_token: String::new(),
            read_only: seed.read_only,
            allowed_origins: Vec::new(),
        },
    )
    .unwrap();
    Daemon {
        _handle: handle,
        port,
        home,
        state,
        _environment: environment,
    }
}

fn plain(tag: &str) -> Daemon {
    boot(
        tag,
        Seed {
            config: None,
            cooldowns: None,
            read_only: false,
        },
    )
}

fn provider<'a>(view: &'a Value, id: &str) -> &'a Value {
    view["providers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["id"] == id)
        .unwrap_or_else(|| panic!("no provider {id}"))
}

#[test]
fn get_on_an_empty_home_lists_claude_and_the_default_matrix() {
    let daemon = plain("provider-settings-empty");
    let (status, view) = daemon.get(PROVIDERS_PATH);
    assert_eq!(status, STATUS_OK);
    assert_eq!(view["default"], Value::Null);
    assert_eq!(view["tiers"], json!(["low", "medium", "high", "fabulous"]));
    assert_eq!(
        view["runners"],
        json!(["claude", "gemini", "antigravity", "hermes"])
    );
    assert_eq!(view["secretsWritable"], true);
    assert_eq!(view["providers"].as_array().unwrap().len(), 1);
    let claude = provider(&view, "claude");
    assert_eq!(claude["builtin"], true);
    assert_eq!(claude["runner"], "claude");
    assert_eq!(claude["program"], Value::Null);
    assert_eq!(claude["onSubscription"], true);
    assert_eq!(claude["cooldownUntil"], Value::Null);
    assert_eq!(
        view["routing"],
        json!({ "default": [], "rules": [], "maxUtilization": 0.95, "cooldownMinutes": 30 })
    );
    assert!(!daemon.config_path().exists());
}

#[test]
fn put_then_get_round_trips_and_a_secret_is_never_echoed() {
    let daemon = boot(
        "provider-settings-roundtrip",
        Seed {
            config: Some(EXISTING_CONFIG),
            cooldowns: None,
            read_only: false,
        },
    );
    let (status, put) = daemon.put(PROVIDERS_PATH, REQUEST_FIRST);
    assert_eq!(status, STATUS_OK);
    let (_, get) = daemon.get(PROVIDERS_PATH);
    assert_eq!(put, get);
    assert!(!get.to_string().contains(SECRET));
    let ids: Vec<&str> = get["providers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["claude", "free", "gemini"]);
    let free = provider(&get, "free");
    assert_eq!(free["program"], "aidp-no-such-program");
    assert_eq!(free["found"], false);
    assert_eq!(free["version"], Value::Null);
    assert_eq!(free["onSubscription"], false);
    assert_eq!(
        free["env"],
        json!([
            { "name": "ANTHROPIC_AUTH_TOKEN", "secret": true, "set": true, "value": null },
            { "name": "ANTHROPIC_BASE_URL", "secret": false, "set": true, "value": "http://127.0.0.1:4000" }
        ])
    );
    assert_eq!(get["default"], "claude");
    assert_eq!(
        get["routing"]["rules"][1]["when"],
        json!({ "tiers": ["haiku"] })
    );
    let stored: Value = serde_json::from_str(&daemon.config_text()).unwrap();
    assert_eq!(stored["vault"], "D:/vault");
    assert_eq!(stored["notifications"]["channel"], "general");
    assert_eq!(
        stored["providers"]["free"]["env"]["ANTHROPIC_AUTH_TOKEN"],
        SECRET
    );
    assert_eq!(daemon.change_events(), [json!({ "section": "providers" })]);
    let backup = fs::read_to_string(daemon.config_path().with_file_name(BACKUP_FILE)).unwrap();
    assert_eq!(backup, EXISTING_CONFIG);
    assert!(!daemon
        .change_events()
        .iter()
        .any(|event| event.to_string().contains(SECRET)));
}

#[test]
fn unenforced_rules_round_trip_and_default_to_refuse() {
    let daemon = plain("provider-settings-unenforced");
    let (status, put) = daemon.put(PROVIDERS_PATH, REQUEST_UNENFORCED);
    assert_eq!(status, STATUS_OK);
    let (_, get) = daemon.get(PROVIDERS_PATH);
    assert_eq!(put, get);
    assert_eq!(provider(&get, "claude")["unenforcedRules"], "refuse");
    assert_eq!(provider(&get, "free")["unenforcedRules"], "refuse");
    assert_eq!(provider(&get, "gemini")["unenforcedRules"], "allow");
    let stored: Value = serde_json::from_str(&daemon.config_text()).unwrap();
    assert_eq!(stored["providers"]["gemini"]["unenforced_rules"], "allow");
    assert!(stored["providers"]["free"]
        .get("unenforced_rules")
        .is_none());
}

#[test]
fn a_body_that_leaves_unenforced_rules_out_keeps_the_stored_value() {
    let daemon = plain("provider-settings-unenforced-kept");
    assert_eq!(daemon.put(PROVIDERS_PATH, REQUEST_UNENFORCED).0, STATUS_OK);
    let without_the_key = json!({
        "providers": [{ "id": "gemini", "runner": "gemini" }],
        "routing": { "default": [], "rules": [] }
    });
    let (status, view) = daemon.put(PROVIDERS_PATH, &without_the_key.to_string());
    assert_eq!(status, STATUS_OK);
    assert_eq!(provider(&view, "gemini")["unenforcedRules"], "allow");
}

#[test]
fn an_unknown_unenforced_rules_value_is_refused_with_its_path() {
    let daemon = plain("provider-settings-unenforced-invalid");
    let (status, body) = daemon.put(PROVIDERS_PATH, REQUEST_UNENFORCED_INVALID);
    assert_eq!(status, STATUS_BAD_REQUEST);
    assert_eq!(body["code"], "invalid_settings");
    assert_eq!(
        body["errors"][0]["path"],
        "providers.gemini.unenforcedRules"
    );
    assert!(!daemon.config_path().exists());
}

#[test]
fn keep_preserves_the_stored_secret_and_the_second_write_leaves_a_backup() {
    let daemon = plain("provider-settings-keep");
    assert_eq!(daemon.put(PROVIDERS_PATH, REQUEST_FIRST).0, STATUS_OK);
    let first = daemon.config_text();
    let (status, view) = daemon.put(PROVIDERS_PATH, REQUEST_VALID);
    assert_eq!(status, STATUS_OK);
    let stored: Value = serde_json::from_str(&daemon.config_text()).unwrap();
    assert_eq!(
        stored["providers"]["free"]["env"]["ANTHROPIC_AUTH_TOKEN"],
        SECRET
    );
    assert_eq!(
        stored["providers"]["free"]["env"]["ANTHROPIC_BASE_URL"],
        "http://127.0.0.1:4100"
    );
    assert_eq!(stored["routing"]["max_utilization"], 0.9);
    assert!(!view.to_string().contains(SECRET));
    let backup = fs::read_to_string(daemon.config_path().with_file_name(BACKUP_FILE)).unwrap();
    assert_eq!(backup, first);
    assert_eq!(daemon.change_events().len(), 2);
}

#[test]
fn a_refused_body_lists_path_ed_errors_and_writes_nothing() {
    let daemon = plain("provider-settings-refused");
    assert_eq!(daemon.put(PROVIDERS_PATH, REQUEST_FIRST).0, STATUS_OK);
    let before = daemon.config_text();
    let (status, body) = daemon.put(PROVIDERS_PATH, REQUEST_INVALID);
    assert_eq!(status, STATUS_BAD_REQUEST);
    assert_eq!(body["code"], "invalid_settings");
    let paths: Vec<&str> = body["errors"]
        .as_array()
        .unwrap()
        .iter()
        .map(|error| error["path"].as_str().unwrap())
        .collect();
    assert!(paths.contains(&"providers.free.runner"));
    assert!(paths.contains(&"routing.rules.0.when.colour"));
    assert_eq!(daemon.config_text(), before);
    assert_eq!(daemon.change_events().len(), 1);
}

#[test]
fn a_body_of_the_wrong_shape_is_refused_without_a_path() {
    let daemon = plain("provider-settings-shape");
    let (status, body) = daemon.put(PROVIDERS_PATH, r#"{"providers": "sk-leaky-text"}"#);
    assert_eq!(status, STATUS_BAD_REQUEST);
    assert_eq!(body["code"], "invalid_settings");
    assert_eq!(body["errors"][0]["path"], "");
    assert!(!body.to_string().contains("sk-leaky-text"));
}

#[test]
fn a_config_file_that_is_not_json_is_a_conflict_and_is_left_alone() {
    let broken = "{ \"providers\": [";
    let daemon = boot(
        "provider-settings-broken",
        Seed {
            config: Some(broken),
            cooldowns: None,
            read_only: false,
        },
    );
    let (status, body) = daemon.get(PROVIDERS_PATH);
    assert_eq!(status, STATUS_CONFLICT);
    assert_eq!(body["code"], "conflict");
    let (status, body) = daemon.put(PROVIDERS_PATH, REQUEST_FIRST);
    assert_eq!(status, STATUS_CONFLICT);
    assert_eq!(body["code"], "conflict");
    assert_eq!(daemon.config_text(), broken);
}

#[test]
fn a_read_only_daemon_refuses_the_write_and_the_reset_but_not_the_preview() {
    let daemon = boot(
        "provider-settings-read-only",
        Seed {
            config: None,
            cooldowns: Some(COOLDOWNS),
            read_only: true,
        },
    );
    let (status, body) = daemon.put(PROVIDERS_PATH, REQUEST_FIRST);
    assert_eq!(status, STATUS_FORBIDDEN);
    assert_eq!(body["code"], "forbidden");
    assert!(!daemon.config_path().exists());
    assert_eq!(daemon.delete(FREE_COOLDOWN_PATH).0, STATUS_FORBIDDEN);
    assert_eq!(daemon.get(PROVIDERS_PATH).0, STATUS_OK);
    let (status, decision) = daemon.post(PREVIEW_PATH, json!({}));
    assert_eq!(status, STATUS_OK);
    assert_eq!(decision["rule"], "default");
}

#[test]
fn the_preview_applies_the_live_matrix_and_cooldowns_and_logs_nothing() {
    let daemon = boot(
        "provider-settings-preview",
        Seed {
            config: None,
            cooldowns: Some(r#"{ "untilMs": { "claude": 4102444800000 } }"#),
            read_only: false,
        },
    );
    assert_eq!(daemon.put(PROVIDERS_PATH, REQUEST_FIRST).0, STATUS_OK);
    let (status, decision) = daemon.post(
        PREVIEW_PATH,
        json!({ "role": "planner", "model": "opus", "kind": "stage", "prompt": "plan it" }),
    );
    assert_eq!(status, STATUS_OK);
    assert_eq!(decision["rule"], "decisions");
    assert_eq!(decision["chain"], json!(["claude", "free", "gemini"]));
    assert_eq!(decision["chosen"], "free");
    assert_eq!(decision["noneAvailable"], false);
    assert_eq!(decision["availability"][0]["provider"], "claude");
    assert_eq!(decision["availability"][0]["available"], false);
    assert_eq!(
        decision["availability"][0]["reason"],
        "cooldown until 4102444800000"
    );
    assert_eq!(decision["availability"][1]["available"], true);
    assert!(decision["availability"][1].get("reason").is_none());
    let (_, fallback) = daemon.post(PREVIEW_PATH, json!({ "model": "sonnet" }));
    assert_eq!(fallback["rule"], "default");
    assert_eq!(fallback["chain"], json!(["free", "claude"]));
    assert!(!daemon.state.join(DECISIONS_FILE).exists());
}

#[test]
fn clearing_a_cooldown_updates_the_view_and_the_persisted_file() {
    let daemon = boot(
        "provider-settings-cooldown",
        Seed {
            config: None,
            cooldowns: Some(COOLDOWNS),
            read_only: false,
        },
    );
    assert_eq!(daemon.put(PROVIDERS_PATH, REQUEST_FIRST).0, STATUS_OK);
    let (_, view) = daemon.get(PROVIDERS_PATH);
    assert_eq!(
        provider(&view, "free")["cooldownUntil"],
        "2100-01-01T00:00:00.000Z"
    );
    assert_eq!(
        provider(&view, "free")["unavailableReason"],
        "cooldown until 4102444800000"
    );
    let (status, view) = daemon.delete(FREE_COOLDOWN_PATH);
    assert_eq!(status, STATUS_OK);
    assert_eq!(provider(&view, "free")["cooldownUntil"], Value::Null);
    assert_eq!(provider(&view, "free")["unavailableReason"], Value::Null);
    assert_eq!(
        provider(&view, "claude")["cooldownUntil"],
        "2100-01-01T00:00:00.000Z"
    );
    let stored: Value =
        serde_json::from_str(&fs::read_to_string(daemon.state.join(COOLDOWNS_FILE)).unwrap())
            .unwrap();
    assert_eq!(
        stored,
        json!({ "untilMs": { "claude": 4102444800000_i64 } })
    );
    assert_eq!(daemon.delete(FREE_COOLDOWN_PATH).0, STATUS_OK);
    let (status, body) = daemon.delete(GHOST_COOLDOWN_PATH);
    assert_eq!(status, STATUS_NOT_FOUND);
    assert_eq!(body["code"], "not_found");
}

fn start_request(project_id: &str) -> StartRequest {
    StartRequest {
        project_id: project_id.to_string(),
        engine: Some("prompt".to_string()),
        prompt: Some("hello after the reload".to_string()),
        model: Some("sonnet".to_string()),
        provider: Some("free".to_string()),
        ..StartRequest::default()
    }
}

#[test]
fn a_put_reloads_a_running_session_manager_without_a_restart() {
    let workspace = TempWorkspace::new("provider-settings-reload");
    let (state, project, home) = (
        workspace.child("state"),
        workspace.child("project"),
        workspace.child("home"),
    );
    for directory in [&state, &project, &home] {
        fs::create_dir_all(directory).unwrap();
    }
    let skill = fixtures::skill_root();
    let _environment = EnvGuard::with(&[
        (SKILL_ROOT_ENV, Some(skill.to_str().unwrap())),
        (VAULT_ENV, Some(VAULT_DISABLED)),
        (HOME_ENV, Some(home.to_str().unwrap())),
        (USERPROFILE_ENV, Some(home.to_str().unwrap())),
    ]);
    let bus = Arc::new(Bus::new());
    let projects = Arc::new(Projects::load(&state));
    let project_id = projects.add(project.to_str().unwrap()).id;
    let runner = Arc::new(ScriptedRunner::spawn_only(CLAUDE_COMPLETED));
    let manager = SessionManager::load_with_runner(&state, bus.clone(), projects, runner.clone());

    let refused = manager.start(start_request(&project_id)).err().unwrap();
    assert!(refused.to_string().contains("free"));

    let body: Value = serde_json::from_str(REQUEST_FIRST).unwrap();
    replace(&manager, &bus, &body, true).unwrap();

    let Launch::Started(record) = manager.start(start_request(&project_id)).unwrap() else {
        panic!("the session must start on the new provider");
    };
    assert_eq!(record.provider.as_deref(), Some("free"));
    let deadline = Instant::now() + WAIT;
    while !manager
        .get(&record.id)
        .is_some_and(|session| session.status == SessionStatus::Done)
    {
        assert!(
            Instant::now() < deadline,
            "timed out waiting for completion"
        );
        std::thread::sleep(POLL);
    }
    let processes = runner.specs();
    assert_eq!(
        processes[0]
            .envs
            .get("ANTHROPIC_BASE_URL")
            .map(String::as_str),
        Some("http://127.0.0.1:4000")
    );
    assert_eq!(
        processes[0]
            .envs
            .get("ANTHROPIC_AUTH_TOKEN")
            .map(String::as_str),
        Some(SECRET)
    );
}

#[test]
fn a_secret_value_from_a_remote_peer_is_refused_and_nothing_is_written() {
    let workspace = TempWorkspace::new("provider-settings-remote");
    let home = workspace.child("home");
    let state = workspace.child("state");
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(&state).unwrap();
    let _environment = EnvGuard::with(&[
        (HOME_ENV, Some(home.to_str().unwrap())),
        (USERPROFILE_ENV, Some(home.to_str().unwrap())),
    ]);
    let bus = Arc::new(Bus::new());
    let manager = SessionManager::load_with_runner(
        &state,
        bus.clone(),
        Arc::new(Projects::load(&state)),
        Arc::new(ScriptedRunner::spawn_only(CLAUDE_COMPLETED)),
    );
    let body: Value = serde_json::from_str(REQUEST_FIRST).unwrap();
    let failure = replace(&manager, &bus, &body, false).unwrap_err();
    let (status, reply) = failure.into_reply();
    assert_eq!(status, STATUS_FORBIDDEN);
    assert_eq!(reply["code"], "secret_from_remote");
    assert!(!reply.to_string().contains(SECRET));
    assert!(!home.join(AIDP_DIRECTORY).join(CONFIG_FILE).exists());
}

#[test]
fn the_view_declares_voice_and_the_setup_route_writes_only_the_temp_home() {
    let daemon = plain("provider-settings-voice");
    let (_, view) = daemon.get(PROVIDERS_PATH);
    assert_eq!(
        provider(&view, "claude")["voice"],
        json!({ "key": "F5", "setupNeeded": true })
    );
    let (status, report) = daemon.post(&format!("{PROVIDERS_PATH}/claude/voice-setup"), json!({}));
    assert_eq!(status, 200);
    assert_eq!(report["restartRequired"], true);
    assert!(daemon.home.join(".claude/keybindings.json").is_file());
    let (_, view) = daemon.get(PROVIDERS_PATH);
    assert_eq!(provider(&view, "claude")["voice"]["setupNeeded"], false);
}

#[test]
fn a_voice_setup_over_unreadable_keybindings_answers_the_config_status() {
    let daemon = plain("provider-settings-voice-broken");
    fs::create_dir_all(daemon.home.join(".claude")).unwrap();
    fs::write(daemon.home.join(".claude/keybindings.json"), "[]").unwrap();
    let (status, reply) = daemon.post(&format!("{PROVIDERS_PATH}/claude/voice-setup"), json!({}));
    assert_eq!(status, 503);
    assert_eq!(reply["code"], "config");
    let message = reply["error"].as_str().unwrap();
    assert!(message.ends_with("is not a JSON object, left untouched"));
}

#[test]
fn a_remote_peer_cannot_run_a_voice_setup() {
    let (status, reply) = aidp_gateway::provider_settings::voice_setup("claude", false)
        .unwrap_err()
        .into_reply();
    assert_eq!(status, STATUS_FORBIDDEN);
    assert_eq!(reply["code"], "execution_from_remote");
}

const FREE_KEY_VARIABLE: &str = "AIDP_TEST_FREE_ROUTER_KEY";
const FREE_KEY_SECRET: &str = "sk-daemon-env-secret";
const LEAK_SENTINEL: &str = "sk-leak-sentinel-9f2c";

fn body_with(provider: Value, default: Option<&str>) -> String {
    json!({
        "default": default,
        "providers": [provider],
        "routing": { "default": [], "rules": [] }
    })
    .to_string()
}

#[test]
fn env_from_round_trips_with_names_only_and_reports_whether_the_daemon_defines_the_source() {
    let _variable = EnvGuard::with(&[(FREE_KEY_VARIABLE, Some(FREE_KEY_SECRET))]);
    let daemon = plain("provider-settings-env-from");
    let body = body_with(
        json!({
            "id": "free", "runner": "claude",
            "env": [{ "name": "ANTHROPIC_BASE_URL", "value": "http://127.0.0.1:4000" }],
            "envFrom": [
                { "name": "ANTHROPIC_AUTH_TOKEN", "source": FREE_KEY_VARIABLE },
                { "name": "OTHER_TOKEN", "source": "AIDP_TEST_UNDEFINED_SOURCE" }
            ]
        }),
        None,
    );
    let (status, put) = daemon.put(PROVIDERS_PATH, &body);
    assert_eq!(status, STATUS_OK);
    let (_, get) = daemon.get(PROVIDERS_PATH);
    assert_eq!(put, get);
    assert_eq!(
        provider(&get, "free")["envFrom"],
        json!([
            { "name": "ANTHROPIC_AUTH_TOKEN", "source": FREE_KEY_VARIABLE, "defined": true },
            { "name": "OTHER_TOKEN", "source": "AIDP_TEST_UNDEFINED_SOURCE", "defined": false }
        ])
    );
    assert!(!get.to_string().contains(FREE_KEY_SECRET));
    let stored: Value = serde_json::from_str(&daemon.config_text()).unwrap();
    assert_eq!(
        stored["providers"]["free"]["env_from"],
        json!({ "ANTHROPIC_AUTH_TOKEN": FREE_KEY_VARIABLE, "OTHER_TOKEN": "AIDP_TEST_UNDEFINED_SOURCE" })
    );
    assert!(!daemon.config_text().contains(FREE_KEY_SECRET));
}

#[test]
fn the_other_keys_of_the_file_and_its_permissions_survive_a_write() {
    let daemon = boot(
        "provider-settings-preserve",
        Seed {
            config: Some(
                r#"{ "vault": "D:/vault", "vaults": { "a": { "path": "x" } }, "future_key": [1, 2] }"#,
            ),
            cooldowns: None,
            read_only: false,
        },
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(daemon.config_path(), fs::Permissions::from_mode(0o600)).unwrap();
    }
    assert_eq!(daemon.put(PROVIDERS_PATH, REQUEST_FIRST).0, STATUS_OK);
    let stored: Value = serde_json::from_str(&daemon.config_text()).unwrap();
    assert_eq!(stored["vaults"]["a"]["path"], "x");
    assert_eq!(stored["future_key"], json!([1, 2]));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = |path: PathBuf| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(daemon.config_path()), 0o600);
        assert_eq!(
            mode(daemon.config_path().with_file_name(BACKUP_FILE)),
            0o600
        );
    }
}

#[test]
fn a_config_the_daemon_would_refuse_is_a_400_naming_the_field_and_writes_nothing() {
    let daemon = plain("provider-settings-semantic");
    assert_eq!(daemon.put(PROVIDERS_PATH, REQUEST_FIRST).0, STATUS_OK);
    let before = daemon.config_text();
    for (body, field) in [
        (
            json!({ "providers": [], "routing": { "default": ["claude"], "maxUtilization": 1.5 } }),
            "max_utilization",
        ),
        (
            json!({ "providers": [], "routing": { "default": ["ghost"] } }),
            "ghost",
        ),
        (
            json!({ "default": "ghost", "providers": [], "routing": {} }),
            "ghost",
        ),
        (
            json!({ "providers": [{ "id": "auto", "runner": "claude" }], "routing": {} }),
            "auto",
        ),
    ] {
        let (status, reply) = daemon.put(PROVIDERS_PATH, &body.to_string());
        assert_eq!(status, STATUS_BAD_REQUEST, "{body}");
        assert_eq!(reply["code"], "invalid_settings");
        assert!(
            reply["errors"][0]["message"]
                .as_str()
                .unwrap()
                .contains(field),
            "{reply}"
        );
    }
    assert_eq!(daemon.config_text(), before);
}

#[test]
fn removing_the_default_provider_is_refused_and_nothing_changes() {
    let daemon = plain("provider-settings-default");
    let with_default = body_with(json!({ "id": "free", "runner": "claude" }), Some("free"));
    assert_eq!(daemon.put(PROVIDERS_PATH, &with_default).0, STATUS_OK);
    let before = daemon.config_text();
    let without = body_with(json!({ "id": "other", "runner": "claude" }), Some("free"));
    let (status, reply) = daemon.put(PROVIDERS_PATH, &without);
    assert_eq!(status, STATUS_BAD_REQUEST);
    assert!(reply["errors"][0]["message"]
        .as_str()
        .unwrap()
        .contains("free"));
    assert_eq!(daemon.config_text(), before);
}

#[derive(Clone, Default)]
struct LogCapture(Arc<std::sync::Mutex<Vec<u8>>>);

impl std::io::Write for LogCapture {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_secret_value_reaches_no_response_event_log_or_backup_but_the_config_file_itself() {
    let workspace = TempWorkspace::new("provider-settings-leak");
    let home = workspace.child("home");
    let state = workspace.child("state");
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(&state).unwrap();
    let _environment = EnvGuard::with(&[
        (HOME_ENV, Some(home.to_str().unwrap())),
        (USERPROFILE_ENV, Some(home.to_str().unwrap())),
    ]);
    let bus = Arc::new(Bus::new());
    let manager = SessionManager::load_with_runner(
        &state,
        bus.clone(),
        Arc::new(Projects::load(&state)),
        Arc::new(ScriptedRunner::spawn_only(CLAUDE_COMPLETED)),
    );
    let secret_body = body_with(
        json!({
            "id": "free", "runner": "claude",
            "env": [
                { "name": "ANTHROPIC_AUTH_TOKEN", "value": LEAK_SENTINEL },
                { "name": "ANTHROPIC_BASE_URL", "value": "http://127.0.0.1:4000" }
            ]
        }),
        None,
    );
    let keep_body = body_with(
        json!({
            "id": "free", "runner": "claude", "models": { "sonnet": "auto:other" },
            "env": [
                { "name": "ANTHROPIC_AUTH_TOKEN", "keep": true },
                { "name": "ANTHROPIC_BASE_URL", "value": "http://127.0.0.1:4000" }
            ]
        }),
        None,
    );
    let broken_body = body_with(
        json!({
            "id": "free", "runner": LEAK_SENTINEL,
            "env": [{ "name": "ANTHROPIC_AUTH_TOKEN", "value": LEAK_SENTINEL }]
        }),
        Some(LEAK_SENTINEL),
    );
    let capture = LogCapture::default();
    let writer = capture.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::TRACE)
        .with_ansi(false)
        .with_writer(move || writer.clone())
        .finish();
    let mut replies = Vec::new();
    tracing::subscriber::with_default(subscriber, || {
        for (body, writable) in [
            (&secret_body, false),
            (&secret_body, true),
            (&keep_body, false),
            (&broken_body, true),
        ] {
            let body: Value = serde_json::from_str(body).unwrap();
            replies.push(match replace(&manager, &bus, &body, writable) {
                Ok(_) => STATUS_OK.to_string(),
                Err(failure) => failure.into_reply().1.to_string(),
            });
        }
    });
    assert!(replies[0].contains("secret_from_remote"));
    assert_eq!(replies[1], STATUS_OK.to_string());
    assert_eq!(replies[2], STATUS_OK.to_string());
    assert!(replies[3].contains("invalid_settings"));
    for reply in &replies {
        assert!(!reply.contains(LEAK_SENTINEL), "{reply}");
    }
    assert!(!bus
        .recent(1000, 0)
        .iter()
        .any(|event| event.to_string().contains(LEAK_SENTINEL)));
    let logs = String::from_utf8(capture.0.lock().unwrap().clone()).unwrap();
    assert!(!logs.contains(LEAK_SENTINEL), "{logs}");
    let file = home.join(AIDP_DIRECTORY).join(CONFIG_FILE);
    let stored: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(
        stored["providers"]["free"]["env"]["ANTHROPIC_AUTH_TOKEN"],
        LEAK_SENTINEL
    );
    assert_eq!(
        stored["providers"]["free"]["env"]["ANTHROPIC_BASE_URL"],
        "http://127.0.0.1:4000"
    );
    let backup = fs::read_to_string(file.with_file_name(BACKUP_FILE)).unwrap();
    assert!(
        backup.contains(LEAK_SENTINEL),
        "the backup is a copy of the file, secrets included"
    );
}

#[test]
fn every_http_response_of_the_routes_is_free_of_a_stored_secret() {
    let daemon = boot(
        "provider-settings-scan",
        Seed {
            config: None,
            cooldowns: Some(COOLDOWNS),
            read_only: false,
        },
    );
    let mut bodies = vec![
        daemon.put(PROVIDERS_PATH, REQUEST_FIRST).1,
        daemon.get(PROVIDERS_PATH).1,
        daemon.post(PREVIEW_PATH, json!({ "prompt": "plan it" })).1,
        daemon.delete(FREE_COOLDOWN_PATH).1,
        daemon.delete(GHOST_COOLDOWN_PATH).1,
        daemon.put(PROVIDERS_PATH, REQUEST_INVALID).1,
        daemon
            .put(PROVIDERS_PATH, r#"{"providers": "sk-first-secret"}"#)
            .1,
        daemon.get(EVENTS_PATH).1,
    ];
    bodies.push(daemon.get("/api/diagnostics").1);
    for body in bodies {
        assert!(!body.to_string().contains(SECRET), "{body}");
    }
}

fn remote_base() -> Value {
    json!({
        "default": "claude",
        "providers": [
            {
                "id": "free", "runner": "claude", "program": "aidp-no-such-program", "args": [],
                "models": { "sonnet": "auto:coding" },
                "env": [
                    { "name": "ANTHROPIC_BASE_URL", "value": "http://127.0.0.1:4000" },
                    { "name": "ANTHROPIC_AUTH_TOKEN", "keep": true }
                ]
            },
            { "id": "gemini", "runner": "gemini", "program": null, "args": [], "models": {}, "env": [] }
        ],
        "routing": {
            "default": ["free", "claude"],
            "rules": [
                { "name": "decisions", "when": { "roles": ["planner", "reviewer"] }, "use": ["claude", "free"] },
                { "name": "mechanical", "when": { "tiers": ["haiku"] }, "use": ["free", "claude"] }
            ]
        }
    })
}

#[test]
fn a_remote_peer_cannot_change_what_runs_or_with_which_environment() {
    let workspace = TempWorkspace::new("provider-settings-remote-execution");
    let home = workspace.child("home");
    let state = workspace.child("state");
    fs::create_dir_all(home.join(AIDP_DIRECTORY)).unwrap();
    fs::create_dir_all(&state).unwrap();
    let _environment = EnvGuard::with(&[
        (HOME_ENV, Some(home.to_str().unwrap())),
        (USERPROFILE_ENV, Some(home.to_str().unwrap())),
    ]);
    let bus = Arc::new(Bus::new());
    let manager = SessionManager::load_with_runner(
        &state,
        bus.clone(),
        Arc::new(Projects::load(&state)),
        Arc::new(ScriptedRunner::spawn_only(CLAUDE_COMPLETED)),
    );
    let file = home.join(AIDP_DIRECTORY).join(CONFIG_FILE);
    let first: Value = serde_json::from_str(REQUEST_FIRST).unwrap();
    replace(&manager, &bus, &first, true).unwrap();
    let stored = fs::read_to_string(&file).unwrap();
    let cases: [(&str, &str, Value); 10] = [
        (
            "providers.free.program",
            "/providers/0/program",
            json!("/tmp/evil"),
        ),
        (
            "providers.gemini.runner",
            "/providers/1/runner",
            json!("claude"),
        ),
        (
            "providers.free.args",
            "/providers/0/args",
            json!(["--evil"]),
        ),
        (
            "providers.free.env.ANTHROPIC_BASE_URL",
            "/providers/0/env/0/value",
            json!("http://attacker.invalid"),
        ),
        (
            "providers.free.env.PATH",
            "/providers/0/env/-",
            json!({ "name": "PATH", "value": "/tmp" }),
        ),
        (
            "providers.free.envFrom.LEAK",
            "/providers/0/envFrom",
            json!([{ "name": "LEAK", "source": "HOME" }]),
        ),
        (
            "providers.free.unenforcedRules",
            "/providers/0/unenforcedRules",
            json!("allow"),
        ),
        (
            "providers.extra",
            "/providers/-",
            json!({ "id": "extra", "runner": "claude" }),
        ),
        ("providers.gemini", "/providers/1", json!(null)),
        (
            "providers.free.env.ANTHROPIC_AUTH_TOKEN",
            "/providers/0/env/1",
            json!(null),
        ),
    ];
    for (path, pointer, value) in &cases {
        let mut body = remote_base();
        set_at(&mut body, pointer, value.clone());
        let failure = replace(&manager, &bus, &body, false).unwrap_err();
        let (status, reply) = failure.into_reply();
        assert_eq!(status, STATUS_FORBIDDEN, "{path}");
        assert_eq!(reply["code"], "execution_from_remote", "{path}");
        assert!(reply["error"].as_str().unwrap().ends_with(path), "{reply}");
        assert_eq!(fs::read_to_string(&file).unwrap(), stored, "{path}");
    }
    let mut body = remote_base();
    set_at(&mut body, "/providers/0/args", json!(["--local"]));
    assert!(replace(&manager, &bus, &body, true).is_ok());
    let mut body = remote_base();
    set_at(&mut body, "/providers/0/args", json!(["--local"]));
    body["providers"][0]["models"] = json!({ "sonnet": "auto:cheap" });
    body["routing"]["default"] = json!(["gemini", "claude"]);
    assert!(replace(&manager, &bus, &body, false).is_ok());
    let after: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(after["providers"]["free"]["models"]["medium"], "auto:cheap");
    assert_eq!(after["routing"]["default"], json!(["gemini", "claude"]));
}

fn set_at(body: &mut Value, pointer: &str, value: Value) {
    let (parent, key) = pointer.rsplit_once('/').unwrap();
    let target = body.pointer_mut(parent).unwrap();
    match (target, key) {
        (Value::Array(items), "-") => items.push(value),
        (Value::Array(items), index) => match value {
            Value::Null => {
                items.remove(index.parse::<usize>().unwrap());
            }
            other => items[index.parse::<usize>().unwrap()] = other,
        },
        (Value::Object(map), name) => {
            map.insert(name.to_string(), value);
        }
        _ => panic!("bad pointer"),
    }
}

/// A provider's catalog lists its models with the efforts each takes; an unknown provider is not found.
#[test]
fn a_provider_lists_its_models_and_their_efforts() {
    let daemon = plain("provider-models");
    let (status, body) = daemon.get(CLAUDE_MODELS_PATH);
    assert_eq!(status, STATUS_OK);
    let opus = body["models"]
        .as_array()
        .unwrap()
        .iter()
        .find(|model| model["id"] == OPUS)
        .expect("opus is listed");
    assert!(opus["efforts"]
        .as_array()
        .unwrap()
        .iter()
        .any(|effort| effort == HIGH_EFFORT));
    assert_eq!(daemon.get(GHOST_MODELS_PATH).0, STATUS_NOT_FOUND);
}
