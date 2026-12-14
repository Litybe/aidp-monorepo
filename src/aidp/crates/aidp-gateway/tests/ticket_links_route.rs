//! `PUT /api/tickets/<key>/links` validates the links, and the ticket views carry them.

use aidp_gateway::http::{serve_on, HttpConfig, ServeHandle};
use aidp_testkit::{EnvGuard, TempWorkspace};
use aidp_tickets::model::{Autopilot, IssueType, Priority, Source, Status, Ticket};
use aidp_tickets::store::TicketStore;
use serde_json::{json, Value};
use std::fs;
use std::net::TcpListener;
use std::path::{Path, PathBuf};

const VAULT_ENV: &str = "AIDP_VAULT";
const SERVICE: &str = "svc";
const FIRST: &str = "LOC-1";
const SECOND: &str = "LOC-2";
const UNKNOWN: &str = "LOC-99";
const STATUS_OK: u16 = 200;
const STATUS_BAD_REQUEST: u16 = 400;
const STATUS_NOT_FOUND: u16 = 404;
const STATUS_CONFLICT: u16 = 409;
const OPEN_STATE: &str = "open";
const CLOSED_STATE: &str = "closed";

fn ticket(key: &str, status: Status) -> Ticket {
    let now = chrono::Utc::now();
    Ticket {
        key: key.to_string(),
        source: Source::Local,
        r#type: IssueType::Task,
        summary: key.to_string(),
        status,
        priority: Priority::Medium,
        priority_rank: 0,
        service: SERVICE.to_string(),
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

fn seed_vault(vault: &Path) {
    let store = TicketStore::open(vault).unwrap();
    for (key, status) in [(FIRST, Status::Todo), (SECOND, Status::Todo)] {
        store
            .save(&mut ticket(key, status), "", &serde_yaml::Mapping::new())
            .unwrap();
    }
}

fn boot_server(vault: &Path) -> (ServeHandle, u16) {
    let state_dir: PathBuf = aidp_tickets::state_access::state_dir(vault).unwrap();
    fs::write(state_dir.join(".defaults-seeded"), "").unwrap();
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let config = HttpConfig {
        state_dir,
        vault_root: vault.to_path_buf(),
        hook_token: "hook-secret".to_string(),
        ui_token: "ui-secret".to_string(),
        read_only: false,
        allowed_origins: vec![],
    };
    (serve_on(listener, config).unwrap(), port)
}

fn put_links(port: u16, key: &str, body: Value) -> (u16, Value) {
    let response = ureq::put(&format!("http://127.0.0.1:{port}/api/tickets/{key}/links"))
        .send_json(body)
        .unwrap_or_else(|e| e.into_response().unwrap());
    (
        response.status(),
        response.into_json().unwrap_or(Value::Null),
    )
}

fn get_ticket(port: u16, key: &str) -> Value {
    ureq::get(&format!("http://127.0.0.1:{port}/api/tickets/{key}"))
        .call()
        .unwrap()
        .into_json()
        .unwrap()
}

#[test]
fn links_are_stored_shown_and_validated() {
    let vault = TempWorkspace::new("gw-links-vault");
    let _env = EnvGuard::set(VAULT_ENV, vault.path().to_str().unwrap());
    seed_vault(vault.path());
    let (handle, port) = boot_server(vault.path());

    let (status, reply) = put_links(
        port,
        SECOND,
        json!({ "parent": FIRST, "blockedBy": [FIRST, FIRST] }),
    );
    assert_eq!(status, STATUS_OK);
    assert_eq!(reply["ticket"]["parent"], FIRST);
    assert_eq!(
        reply["ticket"]["blockedBy"],
        json!([{ "key": FIRST, "state": OPEN_STATE }])
    );

    let parent = get_ticket(port, FIRST);
    assert_eq!(parent["ticket"]["children"][0]["key"], SECOND);

    assert_eq!(
        put_links(port, SECOND, json!({ "blockedBy": [SECOND] })).0,
        STATUS_BAD_REQUEST
    );
    assert_eq!(
        put_links(port, SECOND, json!({ "blockedBy": [UNKNOWN] })).0,
        STATUS_BAD_REQUEST
    );
    assert_eq!(
        put_links(port, FIRST, json!({ "blockedBy": [SECOND] })).0,
        STATUS_CONFLICT
    );
    assert_eq!(put_links(port, UNKNOWN, json!({})).0, STATUS_NOT_FOUND);

    let (status, cleared) = put_links(port, SECOND, json!({}));
    assert_eq!(status, STATUS_OK);
    assert_eq!(cleared["ticket"]["blockedBy"], json!([]));
    handle.stop();
}

#[test]
fn a_done_blocker_shows_closed() {
    let vault = TempWorkspace::new("gw-links-vault-done");
    let _env = EnvGuard::set(VAULT_ENV, vault.path().to_str().unwrap());
    seed_vault(vault.path());
    let store = TicketStore::open(vault.path()).unwrap();
    store
        .update(FIRST, |ticket, _, _| {
            ticket.status = Status::Done;
            Ok(())
        })
        .unwrap();
    let (handle, port) = boot_server(vault.path());

    let (_, reply) = put_links(port, SECOND, json!({ "blockedBy": [FIRST] }));

    assert_eq!(reply["ticket"]["blockedBy"][0]["state"], CLOSED_STATE);
    handle.stop();
}
