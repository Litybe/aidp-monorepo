use super::*;
use aidp_testkit::{env_guard::EnvGuard, temp_workspace::TempWorkspace};
use aidp_tickets::models::enums::issue_state::IssueState;
use aidp_tickets::models::github_issue::{GithubIssue, IssueDependency};
use aidp_util::env::OFFLINE_ENV;
use std::sync::atomic::Ordering;
use std::sync::Mutex;

/// One recorded label edit: issue number, labels added, labels removed.
type LabelEdit = (u64, Vec<String>, Vec<String>);

/// A one-repository GitHub that records the label edits it receives.
#[derive(Default)]
struct FakeGithub {
    issues: Vec<GithubIssue>,
    edits: Mutex<Vec<LabelEdit>>,
    listed: Mutex<usize>,
}

impl GithubPort for FakeGithub {
    fn list_open(&self, _repo: &str, _limit: u32) -> anyhow::Result<Vec<GithubIssue>> {
        *self.listed.lock().unwrap() += 1;
        Ok(self.issues.clone())
    }

    fn view(&self, _repo: &str, number: u64) -> anyhow::Result<Option<GithubIssue>> {
        Ok(self.issues.iter().find(|i| i.number == number).cloned())
    }

    fn blocked_by(&self, _repo: &str, _number: u64) -> anyhow::Result<Vec<IssueDependency>> {
        Ok(Vec::new())
    }

    fn edit_labels(
        &self,
        _repo: &str,
        number: u64,
        add: &[String],
        remove: &[String],
    ) -> anyhow::Result<()> {
        self.edits
            .lock()
            .unwrap()
            .push((number, add.to_vec(), remove.to_vec()));
        Ok(())
    }

    fn comment(&self, _repo: &str, _number: u64, _body: &str) -> anyhow::Result<Option<String>> {
        Ok(None)
    }
}

fn issue(number: u64, body: &str, labels: &[&str]) -> GithubIssue {
    GithubIssue {
        number,
        title: format!("Issue {number}"),
        body: body.to_string(),
        labels: labels.iter().map(|l| l.to_string()).collect(),
        milestone: None,
        state: IssueState::Open,
        url: format!("https://github.com/o/r/issues/{number}"),
        created_at: None,
        updated_at: None,
    }
}

fn vault(with_repo: bool) -> TempWorkspace {
    let workspace = TempWorkspace::new("ticket-sync");
    if with_repo {
        aidp_tickets::testing::write_config(workspace.path(), "github:\n  repos: [o/r]\n");
    }
    aidp_tickets::testing::write_routing(
        workspace.path(),
        "rules:\n  - { match: { label: dev }, service: code }\nrepos:\n  code: { route: code, flow: game-code }\n",
    );
    workspace
}

#[test]
fn an_unknown_source_is_refused() {
    let _online = EnvGuard::unset(OFFLINE_ENV);
    let workspace = vault(true);
    let store = TicketStore::open(workspace.path()).unwrap();
    let request = SyncRequest {
        source: Some("jira".to_string()),
        ..SyncRequest::default()
    };
    let error = run(&store, &FakeGithub::default(), &request).unwrap_err();
    assert!(error.downcast_ref::<SyncRefused>().is_some());
}

#[test]
fn no_configured_repository_is_refused() {
    let _online = EnvGuard::unset(OFFLINE_ENV);
    let workspace = vault(false);
    let store = TicketStore::open(workspace.path()).unwrap();
    let error = run(&store, &FakeGithub::default(), &SyncRequest::default()).unwrap_err();
    assert!(error.downcast_ref::<SyncRefused>().is_some());
}

#[test]
fn a_sync_returns_the_report_and_a_view_carries_the_github_fields() {
    let _online = EnvGuard::unset(OFFLINE_ENV);
    let workspace = vault(true);
    let store = TicketStore::open(workspace.path()).unwrap();
    let port = FakeGithub {
        issues: vec![issue(12, "CA-1 le dash", &["dev", "aidp:ready"])],
        ..FakeGithub::default()
    };
    let report = run(
        &store,
        &port,
        &SyncRequest {
            source: Some("github".to_string()),
            ..SyncRequest::default()
        },
    )
    .unwrap();
    assert_eq!(report["created"], 1);
    assert_eq!(report["source"], "github");

    let (ticket, _, _) = store.get("GH-12").unwrap();
    let view = serde_json::to_value(ticket_view(&ticket)).unwrap();
    assert_eq!(view["githubNumber"], 12);
    assert_eq!(view["url"], "https://github.com/o/r/issues/12");
    assert_eq!(view["route"], "code");
    assert_eq!(view["flow"], "game-code");
    assert_eq!(view["labels"], serde_json::json!(["dev", "aidp:ready"]));
    assert!(view["milestone"].is_null());
}

#[test]
fn the_background_pass_writes_back_the_label_of_a_changed_status() {
    let _online = EnvGuard::unset(OFFLINE_ENV);
    let workspace = vault(true);
    let store = TicketStore::open(workspace.path()).unwrap();
    let port = FakeGithub {
        issues: vec![issue(12, "CA-1 le dash", &["dev", "aidp:ready"])],
        ..FakeGithub::default()
    };
    run(&store, &port, &SyncRequest::default()).unwrap();
    assert!(
        port.edits.lock().unwrap().is_empty(),
        "already labelled ready"
    );

    let (mut ticket, body, extra) = store.get("GH-12").unwrap();
    ticket.status = aidp_tickets::model::Status::Queued;
    store.save(&mut ticket, &body, &extra).unwrap();

    let result = background_pass(workspace.path(), &port, false);
    assert!(
        matches!(&result, Ok(SyncOutcome::Pushed { pushed: 1, errors }) if errors.is_empty()),
        "{result:?}"
    );
    let edits = port.edits.lock().unwrap().clone();
    assert_eq!(edits.len(), 1);
    assert_eq!(edits[0].1, vec!["aidp:queued".to_string()]);
    assert_eq!(edits[0].2, vec!["aidp:ready".to_string()]);
}

#[test]
fn after_tick_does_nothing_without_a_configured_repository() {
    let _online = EnvGuard::unset(OFFLINE_ENV);
    let workspace = vault(false);
    after_tick(&TicketStore::open(workspace.path()).unwrap());
    assert!(!RUNNING.load(Ordering::SeqCst));
}

#[test]
fn after_tick_spawns_nothing_once_every_mirror_was_pushed() {
    let _online = EnvGuard::unset(OFFLINE_ENV);
    let workspace = vault(true);
    let store = TicketStore::open(workspace.path()).unwrap();
    let port = FakeGithub {
        issues: vec![issue(12, "CA-1 le dash", &["dev", "aidp:ready"])],
        ..FakeGithub::default()
    };
    run(&store, &port, &SyncRequest::default()).unwrap();
    *LAST_PULL.lock().unwrap() = Some(Instant::now());
    background_pass(workspace.path(), &port, false).unwrap();
    let writes_before = port.edits.lock().unwrap().len();
    after_tick(&store);
    assert!(
        !RUNNING.load(Ordering::SeqCst),
        "no thread for an unchanged mirror"
    );
    assert_eq!(port.edits.lock().unwrap().len(), writes_before);
}

#[test]
fn failed_push_passes_back_off_exponentially_and_a_success_resets_them() {
    let _online = EnvGuard::unset(OFFLINE_ENV);
    assert_eq!(backoff_after(1), Duration::from_secs(30));
    assert_eq!(backoff_after(2), Duration::from_secs(60));
    assert_eq!(backoff_after(3), Duration::from_secs(120));
    assert_eq!(backoff_after(40), PUSH_BACKOFF_CAP);

    let workspace = vault(true);
    let store = TicketStore::open(workspace.path()).unwrap();
    let now = Instant::now();
    assert!(push_wanted(&store, now), "never pushed: due");
    record_push_result(workspace.path(), false, now);
    assert!(!push_wanted(&store, now + Duration::from_secs(29)));
    record_push_result(workspace.path(), false, now);
    assert!(!push_wanted(&store, now + Duration::from_secs(59)));
    assert!(push_wanted(&store, now + Duration::from_secs(61)));
    record_push_result(workspace.path(), true, now);
    assert!(push_wanted(&store, now));
}

#[test]
fn the_push_watermark_survives_a_restart() {
    let _online = EnvGuard::unset(OFFLINE_ENV);
    let workspace = vault(true);
    let store = TicketStore::open(workspace.path()).unwrap();
    assert_eq!(watermark_of(&store), None);
    set_watermark(&store, 1_700_000_000_123);
    PUSH_WATERMARKS
        .lock()
        .unwrap()
        .as_mut()
        .unwrap()
        .remove(workspace.path());
    assert_eq!(watermark_of(&store), Some(1_700_000_000_123));
}

#[test]
fn with_the_offline_switch_on_no_github_call_is_made() {
    let online = EnvGuard::unset(OFFLINE_ENV);
    let workspace = vault(true);
    let store = TicketStore::open(workspace.path()).unwrap();
    let port = FakeGithub {
        issues: vec![issue(12, "CA-1 le dash", &["dev", "aidp:ready"])],
        ..FakeGithub::default()
    };
    run(&store, &port, &SyncRequest::default()).unwrap();
    let (mut ticket, body, extra) = store.get("GH-12").unwrap();
    ticket.status = aidp_tickets::model::Status::Queued;
    store.save(&mut ticket, &body, &extra).unwrap();
    let calls_before = *port.listed.lock().unwrap();
    drop(online);

    let _offline = EnvGuard::set(OFFLINE_ENV, "1");
    *LAST_PULL.lock().unwrap() = None;
    after_tick(&store);
    assert!(!RUNNING.load(Ordering::SeqCst), "no thread is started");
    let pulled = background_pass(workspace.path(), &port, true);
    let pushed = background_pass(workspace.path(), &port, false);
    assert!(matches!(pulled, Ok(SyncOutcome::Offline)));
    assert!(matches!(pushed, Ok(SyncOutcome::Offline)));
    assert_eq!(*port.listed.lock().unwrap(), calls_before);
    assert!(port.edits.lock().unwrap().is_empty());
    let refused = handle(&store, &SyncRequest::default()).unwrap_err();
    assert!(refused.downcast_ref::<SyncRefused>().is_some(), "{refused}");
}

#[test]
fn a_background_pass_without_a_store_says_why() {
    let _online = EnvGuard::unset(OFFLINE_ENV);
    let workspace = vault(true);
    TicketStore::open(workspace.path()).unwrap();
    let (database, _) = aidp_state::vault_binding::resolve_for_vault(workspace.path()).unwrap();
    let other = TempWorkspace::new("ticket-sync-other");
    aidp_state::vault_binding::bind_vault(other.path(), database);
    let result = background_pass(other.path(), &FakeGithub::default(), true);
    assert!(
        matches!(result, Err(TicketSyncError::Open(_))),
        "{result:?}"
    );
}

#[test]
fn a_panicking_pass_releases_its_claim() {
    static CLAIM: AtomicBool = AtomicBool::new(false);
    let pass = std::thread::spawn(|| {
        let _guard = PassGuard::claim(&CLAIM).unwrap();
        assert!(PassGuard::claim(&CLAIM).is_none());
        panic!("the pass fails half way");
    });
    assert!(pass.join().is_err());
    assert!(PassGuard::claim(&CLAIM).is_some());
}

#[test]
fn a_view_adds_its_keys_to_the_frontmatter_with_null_for_what_is_unset() {
    let ticket = Ticket::new("LOC-1", Source::Local, "s", "code", chrono::Utc::now());
    let mut expected = serde_json::to_value(&ticket).unwrap();
    let added = serde_json::json!({
        "githubNumber": null, "url": null, "phase": ticket.autopilot.phase().as_str(),
        "branch": null, "route": null, "milestone": null, "labels": [],
        "parent": null, "blockedBy": [], "links": {},
    });
    for (key, value) in added.as_object().unwrap() {
        expected[key] = value.clone();
    }
    assert_eq!(
        serde_json::to_value(ticket_view(&ticket)).unwrap(),
        expected
    );
}
