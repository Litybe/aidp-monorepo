use super::*;
use crate::models::attention_signal::AttentionSignal;
use crate::models::enums::attention_signal_kind::AttentionSignalKind;
use aidp_integrations::models::enums::squad_degraded_kind::SquadDegradedKind;
use aidp_integrations::models::squad_degraded::SquadDegraded;

const REPO: &str = "org/repo";
const SHA: &str = "abc";
const FIRST: &str = "2026-01-01T00:00:00Z";
const SECOND: &str = "2026-01-02T00:00:00Z";

fn signal(fingerprint: &str, notify: bool) -> AttentionSignal {
    AttentionSignal {
        kind: AttentionSignalKind::Conflict,
        fingerprint: fingerprint.to_string(),
        detail: None,
        notify,
    }
}

/// A listing of `repos` with no open pull request.
fn listing(repos: &[&str], degraded: Vec<SquadDegraded>) -> SquadPrs {
    SquadPrs {
        fetched_at: FIRST.to_string(),
        me: "me".to_string(),
        repos: repos.iter().map(ToString::to_string).collect(),
        prs: Vec::new(),
        degraded,
    }
}

fn pull(number: u64, unseen: bool, signals: &[AttentionSignal]) -> PrSignals {
    PrSignals {
        repo: REPO.to_string(),
        number,
        head_sha: SHA.to_string(),
        unseen,
        signals: signals.to_vec(),
    }
}

fn upsert_new(
    store: &PrAttention,
    signals: &[AttentionSignal],
    now: &str,
) -> Vec<PrAttentionRecord> {
    store.record(&listing(&[], Vec::new()), &[pull(1, false, signals)], now)
}

#[test]
fn a_batch_announces_only_the_pull_requests_already_seen() {
    let dir = tempfile::tempdir().unwrap();
    let store = PrAttention::new(dir.path());
    let pulls = [
        pull(1, false, &[signal("seen", true)]),
        pull(2, true, &[signal("baseline", true)]),
    ];

    let announced = store.record(&listing(&[], Vec::new()), &pulls, FIRST);

    assert_eq!(announced.len(), 1);
    assert_eq!(announced[0].fingerprint, "seen");
    assert_eq!(store.list(false).len(), 2);
    assert_eq!(store.list(true), announced);
}

#[test]
fn a_closed_pull_request_keeps_only_its_unread_records() {
    let dir = tempfile::tempdir().unwrap();
    let store = PrAttention::new(dir.path());
    let pulls = [
        pull(1, false, &[signal("unread", true)]),
        pull(2, true, &[signal("read", true)]),
    ];
    store.record(&listing(&[], Vec::new()), &pulls, FIRST);
    let failed = SquadDegraded {
        kind: SquadDegradedKind::Repo,
        repos: vec![REPO.to_string()],
        message: "boom".to_string(),
    };

    store.record(&listing(&[REPO], vec![failed]), &[], SECOND);
    assert_eq!(store.list(false).len(), 2);

    store.record(&listing(&[REPO], Vec::new()), &[], SECOND);
    let listed = store.list(false);
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].fingerprint, "unread");
}

#[test]
fn same_signal_dedups_across_restart() {
    let dir = tempfile::tempdir().unwrap();
    let store = PrAttention::new(dir.path());
    let signals = [signal("fp1", true)];
    assert_eq!(upsert_new(&store, &signals, FIRST).len(), 1);
    assert!(upsert_new(&store, &signals, SECOND).is_empty());
    let restarted = PrAttention::new(dir.path());
    assert!(upsert_new(&restarted, &signals, SECOND).is_empty());
    let listed = restarted.list(false);
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].first_seen, FIRST);
}

#[test]
fn new_sha_fingerprint_makes_new_record() {
    let dir = tempfile::tempdir().unwrap();
    let store = PrAttention::new(dir.path());
    upsert_new(&store, &[signal("fp-a", true)], FIRST);
    let created = upsert_new(&store, &[signal("fp-b", true)], SECOND);
    assert_eq!(created.len(), 1);
    let listed = store.list(false);
    assert_eq!(listed.len(), 2);
    assert_eq!(listed[0].fingerprint, "fp-b");
}

#[test]
fn mark_read_by_fingerprints_and_all() {
    let dir = tempfile::tempdir().unwrap();
    let store = PrAttention::new(dir.path());
    upsert_new(
        &store,
        &[signal("a", true), signal("b", true), signal("c", true)],
        FIRST,
    );
    let some = AttentionReadRequest {
        fingerprints: Some(vec!["a".to_string()]),
        all: None,
    };
    assert_eq!(store.mark_read(&some), 1);
    assert_eq!(store.mark_read(&some), 0);
    assert_eq!(store.list(true).len(), 2);
    let everything = AttentionReadRequest {
        fingerprints: None,
        all: Some(true),
    };
    assert_eq!(store.mark_read(&everything), 2);
    assert!(store.list(true).is_empty());
    assert_eq!(store.list(false).len(), 3);
}

#[test]
fn silent_records_are_persisted() {
    let dir = tempfile::tempdir().unwrap();
    let store = PrAttention::new(dir.path());
    let created = upsert_new(&store, &[signal("quiet", false)], FIRST);
    assert!(!created[0].notified);
    assert!(!PrAttention::new(dir.path()).list(false)[0].notified);
}

#[test]
fn requests_made_during_a_pass_share_one_further_pass() {
    let passes = super::CoalescedPass::default();
    assert!(passes.request());
    assert!(!passes.request());
    assert!(!passes.request());

    let mut runs = 0;
    passes.run(|| runs += 1);

    assert_eq!(runs, 2);
    assert!(passes.request());
}

#[test]
fn a_pass_that_panics_leaves_the_next_request_to_run() {
    let passes = super::CoalescedPass::default();
    assert!(passes.request());

    let pass = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        passes.run(|| panic!("pass failed"));
    }));

    assert!(pass.is_err());
    assert!(passes.request());
}
