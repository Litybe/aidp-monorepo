//! `GET` and `PUT` of `/api/settings/routing|budget|models` on a really-started daemon.

use aidp_gateway::http::{serve_on, HttpConfig, ServeHandle};
use aidp_testkit::TempWorkspace;
use serde_json::{json, Value};
use std::fs;
use std::net::TcpListener;
use std::path::PathBuf;

const ROUTING_FIXTURE: &str = include_str!("fixtures/settings/routing.yaml");
const CONFIG_FIXTURE: &str = include_str!("fixtures/settings/config.yaml");
const BUDGET_PATH: &str = "/api/settings/budget";
const ROUTING_PATH: &str = "/api/settings/routing";
const MODELS_PATH: &str = "/api/settings/models";
const SYSTEM_PATH: &str = "/api/settings/system";
const UNKNOWN_PATH: &str = "/api/settings/unknown";
const EVENTS_PATH: &str = "/api/events/recent?limit=500";
const CONFIG_FILE: &str = "config.yaml";
const ROUTING_FILE: &str = "routing.yaml";
const AUTOMATIONS_FILE: &str = "automations.json";
const CORRUPT_AUTOMATIONS: &str = "[{ \"id\": \"broken";
const SEEDED_MARKER: &str = ".defaults-seeded";
const EVENT_SETTINGS_CHANGED: &str = "settings.changed";
const STATUS_OK: u16 = 200;
const STATUS_BAD_REQUEST: u16 = 400;
const STATUS_FORBIDDEN: u16 = 403;
const STATUS_NOT_FOUND: u16 = 404;
const STATUS_CONFLICT: u16 = 409;
const PAUSE_PATH: &str = "/api/dispatcher/pause";
const TICK_PATH: &str = "/api/dispatcher/tick";
const DISPATCHER_PATH: &str = "/api/dispatcher";
const DIAGNOSTICS_PATH: &str = "/api/diagnostics";
const UTF8_BOM: [u8; 3] = [0xEF, 0xBB, 0xBF];
const MISTYPED_CONFIG: &str = "budget: [1, 2]
dispatcher: 5
";
const BROKEN_CONFIG: &str = "dispatcher:\n  paused: [unclosed\nbudget: {\n";

struct Daemon {
    handle: ServeHandle,
    port: u16,
    vault: PathBuf,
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

    fn post(&self, path: &str) -> (u16, Value) {
        self.call(ureq::post(&self.url(path)).send_json(json!({})))
    }

    fn post_body(&self, path: &str, body: Value) -> (u16, Value) {
        self.call(ureq::post(&self.url(path)).send_json(body))
    }

    fn put(&self, path: &str, body: Value) -> (u16, Value) {
        self.call(ureq::put(&self.url(path)).send_json(body))
    }

    fn text(&self, name: &str) -> String {
        fs::read_to_string(
            aidp_tickets::state_access::state_dir(&self.vault)
                .unwrap()
                .join(name),
        )
        .unwrap()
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

fn boot(tag: &str, read_only: bool) -> Daemon {
    boot_with_automations(tag, read_only, None)
}

fn boot_with_automations(tag: &str, read_only: bool, automations: Option<&str>) -> Daemon {
    let vault = Box::leak(Box::new(TempWorkspace::new(tag)));
    let vault_root = vault.path().to_path_buf();
    let state = Box::leak(Box::new(TempWorkspace::new(&format!("{tag}-state"))));
    fs::write(state.path().join(CONFIG_FILE), CONFIG_FIXTURE).unwrap();
    fs::write(state.path().join(ROUTING_FILE), ROUTING_FIXTURE).unwrap();
    fs::write(state.path().join(SEEDED_MARKER), "").unwrap();
    if let Some(text) = automations {
        fs::write(state.path().join(AUTOMATIONS_FILE), text).unwrap();
    }
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let handle = serve_on(
        listener,
        HttpConfig {
            state_dir: state.path().to_path_buf(),
            vault_root: vault_root.clone(),
            hook_token: String::new(),
            ui_token: String::new(),
            read_only,
            allowed_origins: Vec::new(),
        },
    )
    .unwrap();
    Daemon {
        handle,
        port,
        vault: vault_root,
    }
}

#[test]
fn budget_get_then_put_writes_the_file_and_publishes_one_event() {
    let daemon = boot("settings-budget", false);

    let (status, before) = daemon.get(BUDGET_PATH);
    assert_eq!(status, STATUS_OK);
    assert_eq!(before["budget"]["per_ticket"]["code"], 3_000_000);
    assert_eq!(before["dispatcher"]["night"]["enabled"], false);

    let body = json!({
        "budget": { "per_ticket": { "doc": "700k" } },
        "dispatcher": { "night": { "enabled": true, "start": "23:30" }, "stop_at_7d_percent": 80 },
    });
    let (status, after) = daemon.put(BUDGET_PATH, body);

    assert_eq!(status, STATUS_OK);
    assert_eq!(after["reloadRequired"], false);
    assert_eq!(after["changed"], true);
    assert_eq!(after["budget"]["per_ticket"]["doc"], 700_000);
    assert_eq!(after["dispatcher"]["night"]["start"], "23:30");
    assert_eq!(
        daemon.get(BUDGET_PATH).1["dispatcher"]["stop_at_7d_percent"],
        80.0
    );
    assert!(daemon
        .text(CONFIG_FILE)
        .contains("# tickets in-progress at once"));
    assert_eq!(daemon.change_events(), vec![json!({ "section": "budget" })]);

    let (_, unchanged) = daemon.put(BUDGET_PATH, json!({ "dispatcher": { "slots": 5 } }));
    assert_eq!(unchanged["changed"], false);
    assert_eq!(daemon.change_events().len(), 1);
    daemon.handle.stop();
}

#[test]
fn a_refused_put_answers_400_with_every_path_and_changes_nothing() {
    let daemon = boot("settings-errors", false);

    let (status, reply) = daemon.put(
        BUDGET_PATH,
        json!({ "budget": { "per_ticket": { "code": "lots" } }, "dispatcher": { "slots": 0 } }),
    );

    assert_eq!(status, STATUS_BAD_REQUEST);
    assert_eq!(reply["code"], "bad_request");
    let paths: Vec<&str> = reply["errors"]
        .as_array()
        .unwrap()
        .iter()
        .map(|error| error["path"].as_str().unwrap())
        .collect();
    assert_eq!(paths, ["budget.per_ticket.code", "dispatcher.slots"]);
    assert!(reply["errors"][0]["message"]
        .as_str()
        .unwrap()
        .contains("token count"));
    assert_eq!(daemon.text(CONFIG_FILE), CONFIG_FIXTURE);
    assert!(daemon.change_events().is_empty());
    daemon.handle.stop();
}

#[test]
fn routing_and_models_round_trip_over_http() {
    let daemon = boot("settings-routing", false);

    let (status, routing) = daemon.get(ROUTING_PATH);
    assert_eq!(status, STATUS_OK);
    assert_eq!(routing["rules"].as_array().unwrap().len(), 10);
    assert_eq!(routing["repos"]["pixelhood-map"]["flow"], "game-map");

    let mut edited = routing;
    edited["repos"]["pixelhood-map"]["flow"] = json!("game-map-v2");
    let (status, saved) = daemon.put(ROUTING_PATH, edited);
    assert_eq!(status, STATUS_OK);
    assert_eq!(saved["repos"]["pixelhood-map"]["flow"], "game-map-v2");
    assert_eq!(
        daemon.get(ROUTING_PATH).1["repos"]["pixelhood-map"]["flow"],
        "game-map-v2"
    );

    let (status, models) = daemon.put(
        MODELS_PATH,
        json!({ "models": { "code": { "report": "haiku" }, "art": { "review": "sonnet" } } }),
    );
    assert_eq!(status, STATUS_OK);
    assert_eq!(models["models"]["art"]["review"], "sonnet");
    assert_eq!(
        daemon.get(MODELS_PATH).1["models"]["code"]["report"],
        "haiku"
    );
    assert_eq!(
        daemon.change_events(),
        vec![
            json!({ "section": "routing" }),
            json!({ "section": "models" })
        ]
    );
    daemon.handle.stop();
}

#[test]
fn read_only_mode_refuses_a_put_and_still_serves_a_get() {
    let daemon = boot("settings-read-only", true);

    let (status, _) = daemon.put(BUDGET_PATH, json!({ "dispatcher": { "slots": 2 } }));
    assert_eq!(status, STATUS_FORBIDDEN);
    assert_eq!(daemon.get(BUDGET_PATH).0, STATUS_OK);
    assert_eq!(daemon.text(CONFIG_FILE), CONFIG_FIXTURE);
    daemon.handle.stop();
}

#[test]
fn an_unknown_section_is_a_404() {
    let daemon = boot("settings-unknown", false);

    assert_eq!(daemon.get(UNKNOWN_PATH).0, STATUS_NOT_FOUND);
    daemon.handle.stop();
}

impl Daemon {
    fn config_path(&self) -> PathBuf {
        aidp_tickets::state_access::state_dir(&self.vault)
            .unwrap()
            .join(CONFIG_FILE)
    }
}

#[test]
fn an_invalid_config_is_never_rewritten_and_leaves_the_dispatcher_inert() {
    let daemon = boot("settings-invalid-config", false);
    let mut broken = UTF8_BOM.to_vec();
    broken.extend_from_slice(BROKEN_CONFIG.as_bytes());
    fs::write(daemon.config_path(), &broken).unwrap();

    let (status, reply) = daemon.put(BUDGET_PATH, json!({ "dispatcher": { "slots": 5 } }));
    assert_eq!(status, STATUS_CONFLICT, "{reply}");
    let (status, reply) = daemon.post_body(PAUSE_PATH, json!({ "paused": true }));
    assert_eq!(status, STATUS_CONFLICT, "{reply}");
    assert_eq!(reply["code"], "conflict");
    let (status, tick) = daemon.post(TICK_PATH);
    assert_eq!(status, STATUS_OK);
    assert_eq!(tick["mode"], "paused");
    assert_eq!(tick["launched"], json!([]));
    assert!(tick["configError"].as_str().unwrap().contains(CONFIG_FILE));
    let (_, state) = daemon.get(DISPATCHER_PATH);
    assert_eq!(state["paused"], true);
    assert!(state["configError"].as_str().unwrap().contains(CONFIG_FILE));
    let (_, diagnostics) = daemon.get(DIAGNOSTICS_PATH);
    assert_eq!(diagnostics["config"]["ok"], false);
    assert_eq!(diagnostics["ok"], false);
    assert!(diagnostics["config"]["error"]
        .as_str()
        .unwrap()
        .contains(CONFIG_FILE));

    assert_eq!(fs::read(daemon.config_path()).unwrap(), broken);
    daemon.handle.stop();
}

#[test]
fn a_get_of_an_invalid_file_answers_409_instead_of_defaults() {
    let daemon = boot("settings-get-invalid", false);
    fs::write(daemon.config_path(), BROKEN_CONFIG).unwrap();
    fs::write(
        daemon.config_path().with_file_name(ROUTING_FILE),
        BROKEN_CONFIG,
    )
    .unwrap();

    for path in [BUDGET_PATH, MODELS_PATH, ROUTING_PATH] {
        let (status, reply) = daemon.get(path);
        assert_eq!(status, STATUS_CONFLICT, "{path}: {reply}");
        assert_eq!(reply["code"], "conflict", "{path}");
    }
    let (_, budget) = daemon.get(BUDGET_PATH);
    assert!(
        budget["error"].as_str().unwrap().contains(CONFIG_FILE),
        "{budget}"
    );
    let (_, routing) = daemon.get(ROUTING_PATH);
    assert!(
        routing["error"].as_str().unwrap().contains(ROUTING_FILE),
        "{routing}"
    );
    daemon.handle.stop();
}

#[test]
fn a_get_of_a_config_that_does_not_deserialize_answers_409_instead_of_defaults() {
    let daemon = boot("settings-get-mistyped", false);
    fs::write(daemon.config_path(), MISTYPED_CONFIG).unwrap();

    for path in [BUDGET_PATH, MODELS_PATH] {
        let (status, reply) = daemon.get(path);
        assert_eq!(status, STATUS_CONFLICT, "{path}: {reply}");
        assert_eq!(reply["code"], "conflict", "{path}");
        assert!(
            reply["error"].as_str().unwrap().contains(CONFIG_FILE),
            "{reply}"
        );
    }
    daemon.handle.stop();
}

#[test]
fn a_config_saved_with_a_bom_is_read_and_edited_in_place() {
    let daemon = boot("settings-bom-config", false);
    let mut bytes = UTF8_BOM.to_vec();
    bytes.extend_from_slice(CONFIG_FIXTURE.as_bytes());
    fs::write(daemon.config_path(), &bytes).unwrap();

    let (status, before) = daemon.get(BUDGET_PATH);
    assert_eq!(status, STATUS_OK);
    assert_eq!(before["budget"]["per_ticket"]["code"], 3_000_000);
    let (_, diagnostics) = daemon.get(DIAGNOSTICS_PATH);
    assert_eq!(diagnostics["config"]["ok"], true);
    let (status, _) = daemon.put(BUDGET_PATH, json!({ "dispatcher": { "slots": 5 } }));
    assert_eq!(status, STATUS_OK);
    assert!(daemon.text(CONFIG_FILE).contains("slots: 5"));
    daemon.handle.stop();
}

#[test]
fn diagnostics_lists_a_gateway_document_that_cannot_be_read() {
    let daemon = boot_with_automations("settings-corrupt-doc", false, Some(CORRUPT_AUTOMATIONS));
    let (status, diagnostics) = daemon.get(DIAGNOSTICS_PATH);
    assert_eq!(status, STATUS_OK);
    assert_eq!(diagnostics["ok"], false);
    let documents = diagnostics["documents"].as_array().unwrap();
    assert_eq!(documents.len(), 1, "{diagnostics}");
    assert_eq!(documents[0]["file"], AUTOMATIONS_FILE);
    assert!(documents[0]["error"]
        .as_str()
        .unwrap()
        .contains(AUTOMATIONS_FILE));
    daemon.handle.stop();
}

#[test]
fn system_get_put_round_trip_and_read_only_refusal() {
    let daemon = boot("settings-system", false);
    let (status, before) = daemon.get(SYSTEM_PATH);
    assert_eq!(status, STATUS_OK);
    assert_eq!(before["system"], before["defaults"]);

    let (status, after) = daemon.put(
        SYSTEM_PATH,
        json!({ "system": { "caches": { "swr_max_entries": 11 } } }),
    );
    assert_eq!(status, STATUS_OK);
    assert_eq!(after["system"]["caches"]["swr_max_entries"], 11);
    assert_eq!(after["changed"], true);
    assert_eq!(after["reloadRequired"], false);
    assert_eq!(daemon.change_events(), vec![json!({ "section": "system" })]);
    assert!(daemon
        .text(CONFIG_FILE)
        .contains("# tickets in-progress at once"));

    let (status, _) = daemon.put(
        SYSTEM_PATH,
        json!({ "system": { "caches": { "nope": 1 } } }),
    );
    assert_eq!(status, STATUS_BAD_REQUEST);
    assert_eq!(
        before["limits"]["caches"]["swr_max_entries"],
        json!({ "min": 1, "max": 10000 })
    );
    let text = daemon.text(CONFIG_FILE);
    let (status, reply) = daemon.put(
        SYSTEM_PATH,
        json!({ "system": { "gateway": { "action_timeout_seconds": u64::MAX } } }),
    );
    assert_eq!(status, STATUS_BAD_REQUEST);
    assert_eq!(reply["errors"][0]["path"], "gateway.action_timeout_seconds");
    assert_eq!(daemon.text(CONFIG_FILE), text);
    let (status, reply) = daemon.put(
        SYSTEM_PATH,
        json!({ "system": { "gateway": { "max_live_sessions": 0 } } }),
    );
    assert_eq!(status, STATUS_BAD_REQUEST);
    assert_eq!(reply["errors"][0]["path"], "gateway.max_live_sessions");
    assert_eq!(reply["errors"][0]["message"], "must be at least 1");
    assert_eq!(before["unknown"], json!([]));
    assert_eq!(daemon.text(CONFIG_FILE), text);
    daemon.handle.stop();

    let read_only = boot("settings-system-ro", true);
    let (status, _) = read_only.put(SYSTEM_PATH, json!({ "system": {} }));
    assert_eq!(status, STATUS_FORBIDDEN);
    read_only.handle.stop();
}

/// Without the read-only guard the PUT would change the installed git program.
#[test]
fn a_put_cannot_change_the_programs_over_http() {
    let daemon = boot("settings-programs", false);
    let git_before = aidp_core::settings::current().programs.git().to_string();

    let (status, reply) = daemon.put(
        SYSTEM_PATH,
        json!({ "system": { "programs": { "git": "powershell" } } }),
    );

    assert_eq!(status, STATUS_BAD_REQUEST);
    assert_eq!(reply["errors"][0]["path"], "programs.git");
    assert_eq!(
        reply["errors"][0]["message"],
        "read-only over HTTP: edit config.yaml"
    );
    assert_eq!(aidp_core::settings::current().programs.git(), git_before);
    assert_eq!(daemon.text(CONFIG_FILE), CONFIG_FIXTURE);
    daemon.handle.stop();
}
