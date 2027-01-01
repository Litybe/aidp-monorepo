//! Cache behaviour, invalidation and webhook target extraction.

use super::*;
use crate::pr_status_fixture::pr_status;
use aidp_core::{models::process::ProcessSpec, process_runner::SpawnedChild};
use std::cell::Cell;
use std::process::Output;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Arc;

const REPO: &str = "acme/svc";
const NUMBER: u64 = 7;
const WITHIN_TTL_MS: i64 = 19_000;
const BEYOND_TTL_MS: i64 = 21_000;
const START_MS: i64 = 1_000;
const BASE: &str = "master";
const STATUS_SHA: &str = "abc123";
const OTHER_SHA: &str = "def456";
const OTHER_NUMBER: u64 = 8;

struct TickingClock(Arc<AtomicI64>);

impl Clock for TickingClock {
    fn now_utc(&self) -> chrono::DateTime<chrono::Utc> {
        chrono::DateTime::from_timestamp_millis(self.0.load(Ordering::SeqCst)).unwrap()
    }
    fn now_rfc3339(&self) -> String {
        aidp_util::time::iso_millis(self.now_utc())
    }
    fn now_ms(&self) -> i64 {
        self.0.load(Ordering::SeqCst)
    }
}

fn cache_with_time() -> (PrStatusCache, Arc<AtomicI64>) {
    let time = Arc::new(AtomicI64::new(START_MS));
    (
        PrStatusCache::new(Box::new(TickingClock(time.clone()))),
        time,
    )
}

fn fetch_counted(cache: &PrStatusCache, calls: &Cell<u32>, refresh: bool) -> PrStatus {
    cache
        .get(REPO, NUMBER, refresh, || {
            calls.set(calls.get() + 1);
            Ok(pr_status(json!({ "number": calls.get() })))
        })
        .unwrap()
}

#[test]
fn two_reads_within_ttl_fetch_once() {
    let (cache, time) = cache_with_time();
    let calls = Cell::new(0);
    fetch_counted(&cache, &calls, false);
    time.fetch_add(WITHIN_TTL_MS, Ordering::SeqCst);
    fetch_counted(&cache, &calls, false);
    assert_eq!(calls.get(), 1);
}

#[test]
fn refresh_bypasses_the_cache() {
    let (cache, _) = cache_with_time();
    let calls = Cell::new(0);
    fetch_counted(&cache, &calls, false);
    let value = fetch_counted(&cache, &calls, true);
    assert_eq!(calls.get(), 2);
    assert_eq!(value.number, 2);
}

#[test]
fn expired_entry_is_refetched() {
    let (cache, time) = cache_with_time();
    let calls = Cell::new(0);
    fetch_counted(&cache, &calls, false);
    time.fetch_add(BEYOND_TTL_MS, Ordering::SeqCst);
    fetch_counted(&cache, &calls, false);
    assert_eq!(calls.get(), 2);
}

#[test]
fn failed_fetch_is_not_cached() {
    let (cache, _) = cache_with_time();
    let failure = cache.get(REPO, NUMBER, false, || {
        Err(IntegrationError::upstream("down".to_string()))
    });
    assert!(failure.is_err());
    assert_eq!(cache.cached_count(), 0);
}

#[test]
fn invalidate_empties_and_emits_event() {
    let (cache, _) = cache_with_time();
    let bus = Bus::new();
    let calls = Cell::new(0);
    fetch_counted(&cache, &calls, false);
    cache.invalidate(&bus, REPO, NUMBER);
    assert_eq!(cache.cached_count(), 0);
    let events = bus.recent(10, 0);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["type"], PR_STATUS_EVENT);
    assert_eq!(events[0]["data"], json!({ "repo": REPO, "number": NUMBER }));
}

#[test]
fn a_status_read_across_an_invalidation_is_not_cached() {
    let (cache, _) = cache_with_time();
    let bus = Bus::new();
    cache
        .get(REPO, NUMBER, false, || {
            cache.invalidate(&bus, REPO, NUMBER);
            Ok(pr_status(json!({})))
        })
        .unwrap();
    assert_eq!(cache.cached_count(), 0);
}

#[test]
fn rules_are_cached_for_an_hour() {
    let (cache, time) = cache_with_time();
    let calls = Cell::new(0);
    let fetch = || {
        calls.set(calls.get() + 1);
        BranchRules::default()
    };
    cache.rules(REPO, BASE, fetch);
    time.fetch_add(
        aidp_core::models::constants::settings_caches::DEFAULT_PR_RULES_TTL_MS - 1,
        Ordering::SeqCst,
    );
    cache.rules(REPO, BASE, fetch);
    assert_eq!(calls.get(), 1);
    time.fetch_add(2, Ordering::SeqCst);
    cache.rules(REPO, BASE, fetch);
    assert_eq!(calls.get(), 2);
}

/// A degraded rules read is not stored, so the next call fetches again.
#[test]
fn degraded_rules_are_refetched_on_the_next_call() {
    let (cache, _) = cache_with_time();
    let calls = Cell::new(0);
    let fetch = || {
        calls.set(calls.get() + 1);
        BranchRules {
            degraded: true,
            ..BranchRules::default()
        }
    };
    cache.rules(REPO, BASE, fetch);
    cache.rules(REPO, BASE, fetch);
    assert_eq!(calls.get(), 2);
}

/// Only the cached PRs whose head sha matches are dropped, each emitting an event.
#[test]
fn invalidate_by_sha_drops_only_matching_heads() {
    let (cache, _) = cache_with_time();
    let bus = Bus::new();
    cache
        .get(REPO, NUMBER, false, || {
            Ok(pr_status(json!({ "head": { "sha": STATUS_SHA } })))
        })
        .unwrap();
    cache
        .get(REPO, OTHER_NUMBER, false, || {
            Ok(pr_status(json!({ "head": { "sha": OTHER_SHA } })))
        })
        .unwrap();
    cache.invalidate_by_sha(&bus, REPO, STATUS_SHA);
    assert_eq!(cache.cached_count(), 1);
    let events = bus.recent(10, 0);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["data"], json!({ "repo": REPO, "number": NUMBER }));
}

/// A status delivery yields its repository and commit sha.
#[test]
fn it_status_event_yields_repo_and_sha() {
    assert_eq!(
        status_target_from_webhook("status", &fixture("status")),
        Some((REPO.to_string(), STATUS_SHA.to_string()))
    );
    assert_eq!(
        status_target_from_webhook("check_run", &fixture("check_run")),
        None
    );
}

fn fixture(name: &str) -> Value {
    let path = format!(
        "{}/tests/unit/fixtures/prs/{name}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn targets(event: &str) -> Vec<(String, u64)> {
    pr_targets_from_webhook(event, &fixture(event))
}

#[test]
fn it_pull_request_events_yield_their_number() {
    assert_eq!(targets("pull_request"), vec![(REPO.to_string(), 7)]);
    assert_eq!(targets("pull_request_review"), vec![(REPO.to_string(), 8)]);
    assert_eq!(
        targets("pull_request_review_comment"),
        vec![(REPO.to_string(), 9)]
    );
}

#[test]
fn it_check_events_yield_every_attached_pull_request() {
    assert_eq!(
        targets("check_run"),
        vec![(REPO.to_string(), 10), (REPO.to_string(), 11)]
    );
    assert_eq!(targets("check_suite"), vec![(REPO.to_string(), 12)]);
}

#[test]
fn review_threads_and_pull_request_comments_yield_their_number() {
    let repository = json!({ "full_name": REPO });
    let thread = json!({ "repository": repository, "pull_request": { "number": NUMBER } });
    let comment = json!({
        "repository": repository,
        "issue": { "number": NUMBER, "pull_request": {} }
    });
    let issue_only = json!({ "repository": repository, "issue": { "number": NUMBER } });
    let expected = vec![(REPO.to_string(), NUMBER)];
    assert_eq!(
        pr_targets_from_webhook("pull_request_review_thread", &thread),
        expected
    );
    assert_eq!(pr_targets_from_webhook("issue_comment", &comment), expected);
    assert!(pr_targets_from_webhook("issue_comment", &issue_only).is_empty());
}

/// Fails the first `gh run list`, then reports no run.
struct FlakyRuns(AtomicBool);

impl ProcessRunner for FlakyRuns {
    fn output(&self, _: &ProcessSpec) -> std::io::Result<Output> {
        if !self.0.swap(true, Ordering::SeqCst) {
            return Err(std::io::ErrorKind::TimedOut.into());
        }
        Ok(Output {
            status: Default::default(),
            stdout: b"[]".to_vec(),
            stderr: Vec::new(),
        })
    }

    fn spawn(&self, _: &ProcessSpec) -> std::io::Result<Box<dyn SpawnedChild>> {
        Err(std::io::ErrorKind::Unsupported.into())
    }
}

#[test]
fn unreadable_runs_are_unknown_and_read_again() {
    let (cache, time) = cache_with_time();
    let runner = Arc::new(FlakyRuns(AtomicBool::new(false)));
    let verdict = || {
        let (branch, sha) = ("feat/x".to_string(), STATUS_SHA.to_string());
        ci_of_head(
            &cache,
            runner.clone(),
            Path::new("/repo"),
            branch,
            sha,
            false,
        )
        .checks
        .verdict
    };
    assert_eq!(verdict(), CiVerdict::Unknown);
    time.fetch_add(BRANCH_FAILURE_TTL_MS + 1, Ordering::SeqCst);
    assert_eq!(verdict(), CiVerdict::None);
}

#[test]
fn it_status_event_yields_no_target() {
    assert!(targets("status").is_empty());
}

#[test]
fn no_pr_error_carries_a_stable_reason() {
    let error = no_pr_error("feat/LOC-1");
    assert_eq!(error.status(), 404);
    assert_eq!(error.body()["reason"], "no-pull-request");
    assert_eq!(error.error.message, "no pull request for feat/LOC-1");
}

#[test]
fn the_status_ttl_comes_from_the_settings() {
    let mut settings = aidp_core::models::system_settings::SystemSettings::default();
    settings.caches.pr_status_ttl_ms = 60_000;
    aidp_core::settings::install(settings);
    let (cache, time) = cache_with_time();
    let calls = Cell::new(0);
    let fetch = || {
        calls.set(calls.get() + 1);
        Ok(pr_status(json!({})))
    };
    cache.get(REPO, NUMBER, false, fetch).unwrap();
    time.fetch_add(BEYOND_TTL_MS, Ordering::SeqCst);
    cache.get(REPO, NUMBER, false, fetch).unwrap();
    assert_eq!(calls.get(), 1);
}

#[test]
fn session_pr_lists_failed_checks_and_the_blocking_reason() {
    let status = pr_status(json!({
        "number": 7, "url": "https://github.com/a/b/pull/7", "title": "T",
        "state": "open", "isDraft": false, "mergeable": "mergeable",
        "mergeStateStatus": "blocked",
        "checks": {"verdict": "failed", "runs": [
            {"name": "lint", "status": "COMPLETED", "conclusion": "FAILURE"},
            {"name": "test", "status": "IN_PROGRESS", "conclusion": null},
            {"name": "build", "status": "COMPLETED", "conclusion": "SUCCESS"},
            {"name": "ci/legacy", "status": "ERROR", "conclusion": null}
        ]},
        "gate": {"ok": false, "reason": "checks are failing", "items": []}
    }));
    let pr = session_pr_from_status("feat/x", &status);
    assert_eq!(pr.number, 7);
    assert_eq!(pr.checks.failed, ["lint", "ci/legacy"]);
    assert_eq!(pr.checks.pending, 1);
    assert!(pr.blocked);
    assert_eq!(pr.blocked_reason.as_deref(), Some("checks are failing"));
}

#[test]
fn session_pr_of_a_merged_pr_is_not_blocked() {
    let status = pr_status(json!({
        "number": 8, "state": "merged", "isDraft": false,
        "checks": {"verdict": "passed", "runs": []},
        "gate": {"ok": false, "reason": "this PR is already merged", "items": []}
    }));
    let pr = session_pr_from_status("b", &status);
    assert!(!pr.blocked);
    assert_eq!(pr.blocked_reason, None);
    assert_eq!(pr.checks.verdict, CiVerdict::Passed);
}

#[test]
fn a_failed_branch_lookup_is_remembered_for_a_short_time() {
    let (cache, time) = cache_with_time();
    let key = (PathBuf::from("/repo"), "feat/x".to_string());
    assert!(!cache.branch_failed_recently(&key));
    cache.note_branch_failure(key.clone());
    assert!(cache.branch_failed_recently(&key));
    time.fetch_add(BRANCH_FAILURE_TTL_MS + 1, Ordering::SeqCst);
    assert!(!cache.branch_failed_recently(&key));
    cache.note_branch_failure(key.clone());
    cache.clear_branch_failure(&key);
    assert!(!cache.branch_failed_recently(&key));
}

#[test]
fn only_head_is_a_detached_head() {
    assert!(is_detached_head("HEAD"));
    assert!(!is_detached_head("feat/head"));
}

#[test]
fn ci_of_the_head_sha_takes_the_latest_run_of_each_workflow() {
    let runs = json!([
        {"name": "build", "status": "completed", "conclusion": "success", "url": "u1", "headSha": "a"},
        {"name": "test", "status": "completed", "conclusion": "success", "url": "u3", "headSha": "a"},
        {"name": "test", "status": "completed", "conclusion": "failure", "url": "u2", "headSha": "a"},
        {"name": "old", "status": "completed", "conclusion": "failure", "url": "u4", "headSha": "b"}
    ]);
    let ci = ci_from_runs(&runs, "a");
    assert_eq!(
        (ci.checks.verdict, ci.checks.failed.len(), ci.checks.pending),
        (CiVerdict::Passed, 0, 0)
    );
    let failing = ci_from_runs(
        &json!([{"name": "t", "status": "completed", "conclusion": "failure", "url": "u", "headSha": "a"}]),
        "a",
    );
    assert_eq!(
        (failing.checks.verdict, failing.checks.failed),
        (CiVerdict::Failed, vec!["t".to_string()])
    );
    assert_eq!(failing.url.as_deref(), Some("u"));
    let running = ci_from_runs(
        &json!([{"name": "t", "status": "in_progress", "conclusion": "", "url": "u", "headSha": "a"}]),
        "a",
    );
    assert_eq!(
        (running.checks.verdict, running.checks.pending),
        (CiVerdict::Pending, 1)
    );
    assert_eq!(ci_from_runs(&runs, "zzz").checks.verdict, CiVerdict::None);
    assert_eq!(
        ci_from_runs(&Value::Null, "a").checks.verdict,
        CiVerdict::None
    );
}

#[test]
fn negative_ticket_pr_lookup_is_remembered_until_ttl_or_invalidation() {
    let (cache, time) = cache_with_time();
    let bus = Bus::new();
    let key = (PathBuf::from("/repo"), "GH-1".to_string());
    assert!(!cache.ticket_lacks_pr_recently(&key));
    cache.note_ticket_lacks_pr(key.clone());
    assert!(cache.ticket_lacks_pr_recently(&key));
    time.fetch_add(NO_TICKET_PR_TTL_MS - 1, Ordering::SeqCst);
    assert!(cache.ticket_lacks_pr_recently(&key));
    time.fetch_add(2, Ordering::SeqCst);
    assert!(!cache.ticket_lacks_pr_recently(&key));
    cache.note_ticket_lacks_pr(key.clone());
    cache.invalidate(&bus, REPO, NUMBER);
    assert!(!cache.ticket_lacks_pr_recently(&key));
    let stale_generation = cache.ticket_pr_generation();
    cache.invalidate(&bus, REPO, NUMBER);
    cache.note_ticket_lacks_pr_if_current(key.clone(), stale_generation);
    assert!(!cache.ticket_lacks_pr_recently(&key));
}

#[test]
fn pristine_todo_ticket_answers_no_pr_without_probing_gh() {
    let (cache, _) = cache_with_time();
    let cache = Arc::new(cache);
    let now = chrono::Utc::now();
    let mut ticket = Ticket {
        key: "GH-99".to_string(),
        source: aidp_tickets::model::Source::Local,
        r#type: aidp_tickets::model::IssueType::Task,
        summary: "Todo task".to_string(),
        status: Status::Todo,
        priority: aidp_tickets::model::Priority::Medium,
        priority_rank: 0,
        service: "svc".to_string(),
        template: None,
        track: None,
        route: None,
        flow: None,
        labels: Vec::new(),
        components: Vec::new(),
        epic: None,
        assignee: None,
        milestone: None,
        created: now,
        updated: now,
        github: None,
        autopilot: aidp_tickets::model::Autopilot::default(),
        tags: Vec::new(),
    };
    assert!(is_pristine_unstarted(&ticket));
    let error = handle_ticket_pr_cached(&cache, &ticket, "GH-99", Path::new("/missing"), false)
        .unwrap_err();
    assert_eq!(error.status(), 404);
    assert_eq!(error.reason, Some(PrRefusalReason::NoPullRequest));
    ticket.status = Status::InProgress;
    assert!(!is_pristine_unstarted(&ticket));
}

#[test]
fn a_stale_check_is_listed_as_failed() {
    let status = pr_status(json!({
        "number": 9, "state": "open",
        "checks": {"verdict": "failed", "runs": [
            {"name": "lint", "status": "COMPLETED", "conclusion": "STALE"}
        ]}
    }));
    assert_eq!(
        session_pr_from_status("feat/x", &status).checks.failed,
        ["lint"]
    );
    let ci = ci_from_runs(
        &json!([{"name": "t", "status": "completed", "conclusion": "stale", "headSha": "a"}]),
        "a",
    );
    assert_eq!(
        (ci.checks.verdict, ci.checks.failed),
        (CiVerdict::Failed, vec!["t".to_string()])
    );
}
