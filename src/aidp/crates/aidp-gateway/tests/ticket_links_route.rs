//! `PUT /api/tickets/<key>/links` validates the links, and the ticket views carry them.

use crate::common::daemon::TestDaemon;
use aidp_testkit::{env_guard::EnvGuard, temp_workspace::TempWorkspace};
use aidp_tickets::model::{Autopilot, IssueType, Priority, Source, Status, Ticket};
use aidp_tickets::store::TicketStore;
use serde_json::{json, Value};
use std::path::Path;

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

fn put_links(daemon: &TestDaemon, key: &str, body: Value) -> (u16, Value) {
    daemon.put(&format!("/api/tickets/{key}/links"), body)
}

#[test]
fn links_are_stored_shown_and_validated() {
    let vault = TempWorkspace::new("gw-links-vault");
    let _env = EnvGuard::set(VAULT_ENV, vault.path().to_str().unwrap());
    seed_vault(vault.path());
    let daemon = TestDaemon::boot(vault.path());

    let (status, reply) = put_links(
        &daemon,
        SECOND,
        json!({ "parent": FIRST, "blockedBy": [FIRST, FIRST] }),
    );
    assert_eq!(status, STATUS_OK);
    assert_eq!(reply["ticket"]["parent"], FIRST);
    assert_eq!(
        reply["ticket"]["blockedBy"],
        json!([{ "key": FIRST, "state": OPEN_STATE }])
    );

    let (_, parent) = daemon.get(&format!("/api/tickets/{FIRST}"));
    assert_eq!(parent["ticket"]["children"][0]["key"], SECOND);

    assert_eq!(
        put_links(&daemon, SECOND, json!({ "blockedBy": [SECOND] })).0,
        STATUS_BAD_REQUEST
    );
    assert_eq!(
        put_links(&daemon, SECOND, json!({ "blockedBy": [UNKNOWN] })).0,
        STATUS_BAD_REQUEST
    );
    assert_eq!(
        put_links(&daemon, FIRST, json!({ "blockedBy": [SECOND] })).0,
        STATUS_CONFLICT
    );
    assert_eq!(put_links(&daemon, UNKNOWN, json!({})).0, STATUS_NOT_FOUND);

    let (status, cleared) = put_links(&daemon, SECOND, json!({}));
    assert_eq!(status, STATUS_OK);
    assert_eq!(cleared["ticket"]["blockedBy"], json!([]));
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
    let daemon = TestDaemon::boot(vault.path());

    let (_, reply) = put_links(&daemon, SECOND, json!({ "blockedBy": [FIRST] }));

    assert_eq!(reply["ticket"]["blockedBy"][0]["state"], CLOSED_STATE);
}

#[test]
fn include_done_takes_every_switch_value() {
    let vault = TempWorkspace::new("gw-include-done-vault");
    let _env = EnvGuard::set(VAULT_ENV, vault.path().to_str().unwrap());
    seed_vault(vault.path());
    let store = TicketStore::open(vault.path()).unwrap();
    store
        .update(FIRST, |ticket, _, _| {
            ticket.status = Status::Done;
            Ok(())
        })
        .unwrap();
    let daemon = TestDaemon::boot(vault.path());

    let (_, list) = daemon.get("/api/tickets?include_done=1");

    let rows = list.as_array().unwrap();
    assert!(rows.iter().any(|row| row["key"] == FIRST));
}
