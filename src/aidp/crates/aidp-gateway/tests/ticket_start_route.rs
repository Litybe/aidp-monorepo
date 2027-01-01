//! `POST /api/tickets/<key>/start` validates its overrides before it persists them.

use crate::common::daemon::TestDaemon;
use aidp_testkit::{env_guard::EnvGuard, temp_workspace::TempWorkspace};
use aidp_tickets::model::{Autopilot, IssueType, Priority, Source, Status, Ticket};
use aidp_tickets::store::TicketStore;
use serde_json::{json, Value};
use std::fs;
use std::path::Path;

const API_BASE: &str = "/api";
const TICKETS_PREFIX: &str = "/tickets";
const START_SEGMENT: &str = "start";
const VAULT_ENV: &str = "AIDP_VAULT";
const PIPELINES_DIR: &str = "Pipelines";
const TICKET_KEY: &str = "LOC-1";
const ORIGINAL_SERVICE: &str = "svc";
const TARGET_SERVICE: &str = "other";
const BOGUS_TRACK: &str = "bogus";
const STATUS_BAD_REQUEST: u16 = 400;
const STATUS_CONFLICT: u16 = 409;

/// A local ticket routed to [`ORIGINAL_SERVICE`] in the given status.
fn ticket_in(status: Status) -> Ticket {
    let now = chrono::Utc::now();
    Ticket {
        key: TICKET_KEY.to_string(),
        source: Source::Local,
        r#type: IssueType::Task,
        summary: "sample".to_string(),
        status,
        priority: Priority::Medium,
        priority_rank: 0,
        service: ORIGINAL_SERVICE.to_string(),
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

/// Seeds a vault holding one ticket and the known target service folder.
fn seed_vault(vault: &Path, status: Status) {
    fs::create_dir_all(vault.join(PIPELINES_DIR).join(TARGET_SERVICE)).unwrap();
    let store = TicketStore::open(vault).unwrap();
    let mut ticket = ticket_in(status);
    store
        .save(&mut ticket, "", &serde_yaml::Mapping::new())
        .unwrap();
}

/// Posts a start body and returns the status with the JSON reply.
fn post_start(daemon: &TestDaemon, body: Value) -> (u16, Value) {
    let path = format!("{API_BASE}{TICKETS_PREFIX}/{TICKET_KEY}/{START_SEGMENT}");
    daemon.post(&path, body)
}

/// The service the stored note is currently filed under.
fn stored_service(vault: &Path) -> String {
    let (ticket, _, _) = TicketStore::open(vault).unwrap().get(TICKET_KEY).unwrap();
    ticket.service
}

/// A valid start with a service override moves the note to that service.
#[test]
fn service_override_moves_the_note_on_success() {
    let vault = TempWorkspace::new("gw-start-vault");
    let _env = EnvGuard::set(VAULT_ENV, vault.path().to_str().unwrap());
    seed_vault(vault.path(), Status::Todo);
    let daemon = TestDaemon::boot(vault.path());

    post_start(&daemon, json!({ "service": TARGET_SERVICE }));

    assert_eq!(stored_service(vault.path()), TARGET_SERVICE);
}

/// A start the guard refuses leaves the note in its original service.
#[test]
fn start_refused_by_the_guard_leaves_the_note_in_place() {
    let vault = TempWorkspace::new("gw-start-vault-refused");
    let _env = EnvGuard::set(VAULT_ENV, vault.path().to_str().unwrap());
    seed_vault(vault.path(), Status::Done);
    let daemon = TestDaemon::boot(vault.path());

    let (status, _) = post_start(&daemon, json!({ "service": TARGET_SERVICE }));

    assert_eq!(status, 409);
    assert_eq!(stored_service(vault.path()), ORIGINAL_SERVICE);
}

/// A track outside quick, standard and deep answers 400 and changes nothing.
#[test]
fn bogus_track_is_a_bad_request() {
    let vault = TempWorkspace::new("gw-start-vault-track");
    let _env = EnvGuard::set(VAULT_ENV, vault.path().to_str().unwrap());
    seed_vault(vault.path(), Status::Todo);
    let daemon = TestDaemon::boot(vault.path());

    let (status, _) = post_start(
        &daemon,
        json!({ "service": TARGET_SERVICE, "track": BOGUS_TRACK }),
    );

    assert_eq!(status, STATUS_BAD_REQUEST);
    assert_eq!(stored_service(vault.path()), ORIGINAL_SERVICE);
}

/// A purged ticket loads with `detailPurged: true` and an empty body, and a start on it answers 409.
#[test]
fn a_purged_ticket_loads_with_the_marker_and_refuses_a_start() {
    let vault = TempWorkspace::new("gw-start-vault-purged");
    let _env = EnvGuard::set(VAULT_ENV, vault.path().to_str().unwrap());
    seed_vault(vault.path(), Status::Done);
    let store = TicketStore::open(vault.path()).unwrap();
    store
        .database()
        .write(|transaction| {
            transaction.execute("UPDATE tickets SET archived = 1", [])?;
            transaction.execute("UPDATE tickets SET archived_at_ms = 1", [])?;
            Ok(())
        })
        .unwrap();
    assert_eq!(
        aidp_tickets::ticket_purge::purge_details(store.database(), i64::MAX, 10).unwrap(),
        1
    );
    let daemon = TestDaemon::boot(vault.path());

    let (_, shown) = daemon.get(&format!("{API_BASE}{TICKETS_PREFIX}/{TICKET_KEY}"));
    let (status, _) = post_start(&daemon, json!({}));

    assert_eq!(shown["ticket"]["detailPurged"], true);
    assert_eq!(shown["body"], "");
    assert_eq!(status, STATUS_CONFLICT);
}

#[test]
fn an_action_on_an_unknown_ticket_answers_conflict_not_a_missing_route() {
    let vault = TempWorkspace::new("gw-cancel-vault-unknown");
    let _env = EnvGuard::set(VAULT_ENV, vault.path().to_str().unwrap());
    seed_vault(vault.path(), Status::Todo);
    let daemon = TestDaemon::boot(vault.path());

    for (action, request) in [
        ("cancel", json!({})),
        (START_SEGMENT, json!({})),
        ("status", json!({ "status": "done" })),
    ] {
        let path = format!("{API_BASE}{TICKETS_PREFIX}/LOC-404/{action}");
        let (status, body) = daemon.post(&path, request);

        assert_eq!(status, STATUS_CONFLICT, "{action}: {body}");
        assert_eq!(body["code"], "conflict", "{action}");
    }
}

#[test]
fn a_mistyped_body_is_refused_instead_of_read_as_the_default() {
    let vault = TempWorkspace::new("gw-body-vault-mistyped");
    let _env = EnvGuard::set(VAULT_ENV, vault.path().to_str().unwrap());
    seed_vault(vault.path(), Status::Todo);
    let daemon = TestDaemon::boot(vault.path());

    let (status, body) = daemon.post(
        &format!("{API_BASE}/projects/import"),
        json!({ "projects": [1] }),
    );
    assert_eq!(status, STATUS_BAD_REQUEST, "{body}");

    let automation = json!({
        "name": "nightly",
        "trigger": { "kind": "webhook" },
        "action": { "kind": "none" },
    });
    let (_, created) = daemon.post(&format!("{API_BASE}/automations"), automation);
    let id = created["id"].as_str().expect("the automation is created");
    let (status, body) = daemon.put(&format!("{API_BASE}/automations/{id}"), json!([1]));
    assert_eq!(status, STATUS_BAD_REQUEST, "{body}");
}
