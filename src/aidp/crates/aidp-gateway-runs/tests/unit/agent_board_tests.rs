use super::*;
use crate::native_runs::agent_job_builder::fixture::{sample_job, RUN_ID, VALID_REPLY};
use crate::native_runs::reply::REPLY_FILE;
use aidp_core::domain_error::DomainError;
use aidp_gateway_base::models::agent_session_report::AgentSessionReport;
use aidp_gateway_base::models::constants::agent_jobs::{
    REASON_HOST_TIMEOUT, REASON_INTERRUPTED_TWICE, REASON_NO_HOST, REASON_REPLY_REJECTED,
    RESUME_HEADING, RESUME_INSTRUCTION,
};

const LABEL: &str = "implement";
const OTHER_LABEL: &str = "implement#T2";
const NOW: i64 = 1_800_000_000_000;
const SECOND: i64 = 1000;
const OUTCOME_COMPLETED: &str = "completed";
const OUTCOME_FAILED: &str = "failed";
const OUTCOME_RATE_LIMITED: &str = "rate_limited";
const SESSION_ID: &str = "ada:3f2a";

fn open_board(dir: &Path) -> AgentBoard {
    let board = AgentBoard::default();
    board.ensure_open(dir, NOW).unwrap();
    board
}

fn publish(board: &AgentBoard, label: &str, dir: &Path) -> Published {
    board
        .publish_or_attach(label, AgentJobKind::Initial, sample_job(label, dir), NOW)
        .unwrap()
}

fn claim(board: &AgentBoard, job_id: &str, now: i64) -> AgentClaim {
    board
        .claim(job_id, &AgentClaimRequest::default(), now)
        .unwrap()
}

fn result(token: &str, outcome: &str, reason: Option<&str>) -> AgentJobResult {
    AgentJobResult {
        outcome: outcome.to_string(),
        reason: reason.map(str::to_string),
        actor: Some("ada".to_string()),
        agent: Some(AgentSessionReport {
            claim_token: token.to_string(),
            session_id: Some(SESSION_ID.to_string()),
            duration_ms: Some(10),
            ..AgentSessionReport::default()
        }),
    }
}

fn session_error(error: &anyhow::Error) -> &DomainError {
    error.downcast_ref::<DomainError>().unwrap()
}

fn write_reply(dir: &Path, text: &str) {
    std::fs::write(dir.join(REPLY_FILE), text).unwrap();
}

#[test]
fn publishing_numbers_the_jobs_and_writes_them_to_disk() {
    let dir = tempfile::tempdir().unwrap();
    let board = open_board(dir.path());
    let first = publish(&board, LABEL, dir.path());
    let second = publish(&board, OTHER_LABEL, dir.path());
    assert_eq!(first.job_id, format!("agent:{RUN_ID}:1"));
    assert_eq!(second.job_id, format!("agent:{RUN_ID}:2"));
    assert!(first.fresh && second.fresh);
    assert!(dir.path().join(AGENT_JOBS_DIR).join("1.json").is_file());
    assert!(dir.path().join(AGENT_JOBS_DIR).join("2.json").is_file());
}

#[test]
fn a_job_id_round_trips_through_its_parser() {
    let job_id = job_id_of(RUN_ID, 7);
    assert_eq!(parse_job_id(&job_id), Some((RUN_ID, 7)));
    assert_eq!(parse_job_id("action:step:1"), None);
    assert_eq!(parse_job_id("agent:run:x"), None);
}

#[test]
fn publishing_again_for_an_open_label_attaches_to_it() {
    let dir = tempfile::tempdir().unwrap();
    let board = open_board(dir.path());
    let first = publish(&board, LABEL, dir.path());
    let again = publish(&board, LABEL, dir.path());
    assert_eq!(again.job_id, first.job_id);
    assert!(!again.fresh);
}

#[test]
fn a_claim_hides_the_job_and_takes_a_lease() {
    let dir = tempfile::tempdir().unwrap();
    let board = open_board(dir.path());
    let published = publish(&board, LABEL, dir.path());
    let listed = board.summaries(NOW).unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].id, published.job_id);
    assert_eq!(listed[0].name, LABEL);
    assert!(!listed[0].agent.resumed);
    let claimed = claim(&board, &published.job_id, NOW);
    assert!(!claimed.claim_token.is_empty());
    assert_eq!(claimed.lease_seconds, LEASE_SECONDS);
    assert!(!claimed.resumed);
    assert_eq!(claimed.job.id, published.job_id);
    assert!(board.summaries(NOW).unwrap().is_empty());
    assert!(board.has_claimed());
}

#[test]
fn a_second_claim_with_a_live_lease_conflicts() {
    let dir = tempfile::tempdir().unwrap();
    let board = open_board(dir.path());
    let published = publish(&board, LABEL, dir.path());
    claim(&board, &published.job_id, NOW);
    let error = board
        .claim(
            &published.job_id,
            &AgentClaimRequest::default(),
            NOW + SECOND,
        )
        .unwrap_err();
    assert!(matches!(session_error(&error), DomainError::Conflict(_)));
}

#[test]
fn claiming_an_unknown_job_is_not_found() {
    let dir = tempfile::tempdir().unwrap();
    let board = open_board(dir.path());
    let error = board
        .claim(&job_id_of(RUN_ID, 99), &AgentClaimRequest::default(), NOW)
        .unwrap_err();
    assert!(matches!(session_error(&error), DomainError::NotFound(_)));
}

#[test]
fn a_heartbeat_renews_the_lease_and_refuses_a_wrong_token() {
    let dir = tempfile::tempdir().unwrap();
    let board = open_board(dir.path());
    let published = publish(&board, LABEL, dir.path());
    let claimed = claim(&board, &published.job_id, NOW);
    let beat = board
        .heartbeat(&published.job_id, &claimed.claim_token, NOW + 30 * SECOND)
        .unwrap();
    assert!(!beat.cancel_requested);
    assert_ne!(beat.lease_expires_at, claimed.lease_expires_at);
    let error = board
        .heartbeat(&published.job_id, "other", NOW + 31 * SECOND)
        .unwrap_err();
    assert!(matches!(session_error(&error), DomainError::Conflict(_)));
}

#[test]
fn an_expired_lease_returns_the_job_resumed_with_the_resume_note() {
    let dir = tempfile::tempdir().unwrap();
    let board = open_board(dir.path());
    let published = publish(&board, LABEL, dir.path());
    let first = claim(&board, &published.job_id, NOW);
    let expiry = NOW + (LEASE_SECONDS as i64 + 1) * SECOND;
    assert!(board.sweep(expiry).unwrap());
    let listed = board.summaries(expiry).unwrap();
    assert_eq!(listed.len(), 1);
    assert!(listed[0].agent.resumed);
    let stale = board
        .heartbeat(&published.job_id, &first.claim_token, expiry)
        .unwrap_err();
    assert!(matches!(session_error(&stale), DomainError::Conflict(_)));
    let second = claim(&board, &published.job_id, expiry);
    assert!(second.resumed);
    assert_ne!(second.claim_token, first.claim_token);
    assert!(second.job.prompt.text.ends_with(RESUME_INSTRUCTION));
    assert_eq!(
        second.job.prompt.sha256,
        aidp_util::hash::sha256_hex(&second.job.prompt.text)
    );
    assert_eq!(
        second.job.prompt.chars,
        second.job.prompt.text.chars().count()
    );
}

#[test]
fn a_second_expiry_fails_the_job() {
    let dir = tempfile::tempdir().unwrap();
    let board = open_board(dir.path());
    let published = publish(&board, LABEL, dir.path());
    claim(&board, &published.job_id, NOW);
    let lease = (LEASE_SECONDS as i64 + 1) * SECOND;
    board.sweep(NOW + lease).unwrap();
    claim(&board, &published.job_id, NOW + lease);
    board.sweep(NOW + 2 * lease).unwrap();
    let record = board.record(&published.job_id).unwrap();
    assert_eq!(record.phase, AgentJobPhase::Done);
    assert_eq!(
        record.verdict,
        Some(AgentVerdict::Failed(REASON_INTERRUPTED_TWICE.to_string()))
    );
}

#[test]
fn a_job_nobody_claims_fails_after_the_claim_timeout() {
    let dir = tempfile::tempdir().unwrap();
    let board = open_board(dir.path());
    let published = publish(&board, LABEL, dir.path());
    assert!(!board.sweep(NOW + CLAIM_TIMEOUT_MS).unwrap());
    assert!(board.sweep(NOW + CLAIM_TIMEOUT_MS + 1).unwrap());
    let record = board.record(&published.job_id).unwrap();
    assert_eq!(
        record.verdict,
        Some(AgentVerdict::Failed(REASON_NO_HOST.to_string()))
    );
}

#[test]
fn a_session_that_outlives_its_timeout_fails_even_with_a_live_lease() {
    let dir = tempfile::tempdir().unwrap();
    let board = open_board(dir.path());
    let published = publish(&board, LABEL, dir.path());
    let claimed = claim(&board, &published.job_id, NOW);
    let limit = i64::from(claimed.job.timeout_minutes) * MILLIS_PER_MINUTE + SESSION_GRACE_MS;
    let step = (LEASE_SECONDS as i64 - 1) * SECOND;
    let mut beat_at = NOW;
    while beat_at + step < NOW + limit - SECOND {
        beat_at += step;
        board
            .heartbeat(&published.job_id, &claimed.claim_token, beat_at)
            .unwrap();
    }
    assert!(board.sweep(NOW + limit + 1).unwrap());
    let record = board.record(&published.job_id).unwrap();
    assert_eq!(
        record.verdict,
        Some(AgentVerdict::Failed(REASON_HOST_TIMEOUT.to_string()))
    );
}

#[test]
fn a_valid_reply_settles_the_job() {
    let dir = tempfile::tempdir().unwrap();
    write_reply(dir.path(), VALID_REPLY);
    let board = open_board(dir.path());
    let published = publish(&board, LABEL, dir.path());
    let claimed = claim(&board, &published.job_id, NOW);
    let ack = board
        .deliver(
            &published.job_id,
            &result(&claimed.claim_token, OUTCOME_COMPLETED, None),
            NOW,
        )
        .unwrap();
    assert!(ack.accepted && !ack.duplicate);
    assert_eq!(ack.next, NEXT_SETTLED);
    assert_eq!(ack.repair_job_id, None);
    let record = board.record(&published.job_id).unwrap();
    assert_eq!(record.phase, AgentJobPhase::Done);
    assert!(matches!(record.verdict, Some(AgentVerdict::Accepted(_))));
    assert_eq!(
        record.report.and_then(|report| report.session_id),
        Some(SESSION_ID.to_string())
    );
}

#[test]
fn an_invalid_reply_publishes_one_repair_job() {
    let dir = tempfile::tempdir().unwrap();
    let board = open_board(dir.path());
    let published = publish(&board, LABEL, dir.path());
    let claimed = claim(&board, &published.job_id, NOW);
    let ack = board
        .deliver(
            &published.job_id,
            &result(&claimed.claim_token, OUTCOME_COMPLETED, None),
            NOW,
        )
        .unwrap();
    assert_eq!(ack.next, NEXT_REPAIR);
    let repair_id = ack.repair_job_id.unwrap();
    assert_eq!(repair_id, job_id_of(RUN_ID, 2));
    let repair = board.record(&repair_id).unwrap();
    assert_eq!(repair.job.job_kind, AgentJobKind::Repair);
    assert_eq!(repair.job.attempt, 2);
    assert!(repair.job.prompt.text.contains(REPAIR_HEADING));
    assert_eq!(board.summaries(NOW).unwrap()[0].id, repair_id);
    let second = claim(&board, &repair_id, NOW);
    let failed = board
        .deliver(
            &repair_id,
            &result(&second.claim_token, OUTCOME_COMPLETED, None),
            NOW,
        )
        .unwrap();
    assert_eq!(failed.next, NEXT_SETTLED);
    assert!(failed.reason.unwrap().starts_with(REASON_REPLY_REJECTED));
}

#[test]
fn a_repair_job_accepts_the_fixed_reply() {
    let dir = tempfile::tempdir().unwrap();
    let board = open_board(dir.path());
    let published = publish(&board, LABEL, dir.path());
    let claimed = claim(&board, &published.job_id, NOW);
    let ack = board
        .deliver(
            &published.job_id,
            &result(&claimed.claim_token, OUTCOME_COMPLETED, None),
            NOW,
        )
        .unwrap();
    let repair_id = ack.repair_job_id.unwrap();
    write_reply(dir.path(), VALID_REPLY);
    let second = claim(&board, &repair_id, NOW);
    let settled = board
        .deliver(
            &repair_id,
            &result(&second.claim_token, OUTCOME_COMPLETED, None),
            NOW,
        )
        .unwrap();
    assert_eq!(settled.next, NEXT_SETTLED);
    assert!(matches!(
        board.record(&repair_id).unwrap().verdict,
        Some(AgentVerdict::Accepted(_))
    ));
}

#[test]
fn the_same_result_posted_twice_is_a_duplicate_and_another_one_conflicts() {
    let dir = tempfile::tempdir().unwrap();
    write_reply(dir.path(), VALID_REPLY);
    let board = open_board(dir.path());
    let published = publish(&board, LABEL, dir.path());
    let claimed = claim(&board, &published.job_id, NOW);
    let posted = result(&claimed.claim_token, OUTCOME_COMPLETED, None);
    board.deliver(&published.job_id, &posted, NOW).unwrap();
    let again = board.deliver(&published.job_id, &posted, NOW).unwrap();
    assert!(again.accepted && again.duplicate);
    let different = result(&claimed.claim_token, OUTCOME_FAILED, Some("late"));
    let error = board
        .deliver(&published.job_id, &different, NOW)
        .unwrap_err();
    assert!(matches!(session_error(&error), DomainError::Conflict(_)));
}

#[test]
fn a_result_with_a_wrong_token_conflicts() {
    let dir = tempfile::tempdir().unwrap();
    let board = open_board(dir.path());
    let published = publish(&board, LABEL, dir.path());
    claim(&board, &published.job_id, NOW);
    let error = board
        .deliver(
            &published.job_id,
            &result("other", OUTCOME_COMPLETED, None),
            NOW,
        )
        .unwrap_err();
    assert!(matches!(session_error(&error), DomainError::Conflict(_)));
}

#[test]
fn an_unknown_outcome_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let board = open_board(dir.path());
    let published = publish(&board, LABEL, dir.path());
    let claimed = claim(&board, &published.job_id, NOW);
    let error = board
        .deliver(
            &published.job_id,
            &result(&claimed.claim_token, "exploded", None),
            NOW,
        )
        .unwrap_err();
    assert!(matches!(session_error(&error), DomainError::Config(_)));
}

#[test]
fn a_rate_limit_carries_the_retry_delay_in_its_reason() {
    let dir = tempfile::tempdir().unwrap();
    let board = open_board(dir.path());
    let published = publish(&board, LABEL, dir.path());
    let claimed = claim(&board, &published.job_id, NOW);
    let mut posted = result(
        &claimed.claim_token,
        OUTCOME_RATE_LIMITED,
        Some("slow down"),
    );
    posted.agent.as_mut().unwrap().retry_after_seconds = Some(90);
    let ack = board.deliver(&published.job_id, &posted, NOW).unwrap();
    assert_eq!(
        ack.reason.as_deref(),
        Some("session rate limited: slow down (retry after 90s)")
    );
}

#[test]
fn cancelling_closes_open_jobs_and_ignores_late_results() {
    let dir = tempfile::tempdir().unwrap();
    let board = open_board(dir.path());
    let published = publish(&board, LABEL, dir.path());
    let claimed = claim(&board, &published.job_id, NOW);
    let pending = publish(&board, OTHER_LABEL, dir.path());
    assert_eq!(board.cancel_all().unwrap(), 2);
    let beat = board
        .heartbeat(&published.job_id, &claimed.claim_token, NOW + SECOND)
        .unwrap();
    assert!(beat.cancel_requested);
    let late = board
        .deliver(
            &published.job_id,
            &result(&claimed.claim_token, OUTCOME_COMPLETED, None),
            NOW,
        )
        .unwrap();
    assert!(!late.accepted);
    assert_eq!(late.next, NEXT_IGNORED);
    let error = board
        .claim(&pending.job_id, &AgentClaimRequest::default(), NOW)
        .unwrap_err();
    assert!(matches!(session_error(&error), DomainError::Conflict(_)));
    assert!(board.summaries(NOW).unwrap().is_empty());
}

#[test]
fn a_reloaded_board_keeps_its_jobs_and_never_reuses_an_id() {
    let dir = tempfile::tempdir().unwrap();
    let board = open_board(dir.path());
    let published = publish(&board, LABEL, dir.path());
    board.cancel_all().unwrap();
    let reloaded = open_board(dir.path());
    assert_eq!(
        reloaded.record(&published.job_id).unwrap().phase,
        AgentJobPhase::Cancelled
    );
    let fresh = publish(&reloaded, LABEL, dir.path());
    assert!(fresh.fresh);
    assert_eq!(fresh.job_id, job_id_of(RUN_ID, 2));
}

#[test]
fn an_unreadable_job_file_keeps_its_number_and_its_content() {
    let dir = tempfile::tempdir().unwrap();
    let jobs = dir.path().join(AGENT_JOBS_DIR);
    std::fs::create_dir_all(&jobs).unwrap();
    let broken = jobs.join(format!("1.{JOB_FILE_EXTENSION}"));
    std::fs::write(&broken, "{ truncated").unwrap();
    let board = open_board(dir.path());
    assert_eq!(
        publish(&board, LABEL, dir.path()).job_id,
        job_id_of(RUN_ID, 2)
    );
    assert_eq!(std::fs::read_to_string(&broken).unwrap(), "{ truncated");
}

#[test]
fn a_job_folder_that_cannot_be_listed_refuses_to_open() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join(AGENT_JOBS_DIR), "not a folder").unwrap();
    assert!(AgentBoard::default().ensure_open(dir.path(), NOW).is_err());
}

#[test]
fn an_unconsumed_verdict_is_replayed_after_a_reload_until_it_is_consumed() {
    let dir = tempfile::tempdir().unwrap();
    write_reply(dir.path(), VALID_REPLY);
    let board = open_board(dir.path());
    let published = publish(&board, LABEL, dir.path());
    let claimed = claim(&board, &published.job_id, NOW);
    board
        .deliver(
            &published.job_id,
            &result(&claimed.claim_token, OUTCOME_COMPLETED, None),
            NOW,
        )
        .unwrap();
    let reloaded = open_board(dir.path());
    let replay = publish(&reloaded, LABEL, dir.path());
    assert_eq!(replay.job_id, published.job_id);
    assert!(!replay.fresh);
    reloaded.consume(&published.job_id).unwrap();
    let next = publish(&reloaded, LABEL, dir.path());
    assert!(next.fresh);
    assert_ne!(next.job_id, published.job_id);
}

#[test]
fn a_claimed_job_survives_a_reload_with_its_token() {
    let dir = tempfile::tempdir().unwrap();
    let board = open_board(dir.path());
    let published = publish(&board, LABEL, dir.path());
    let claimed = claim(&board, &published.job_id, NOW);
    let reloaded = open_board(dir.path());
    let attached = publish(&reloaded, LABEL, dir.path());
    assert_eq!(attached.job_id, published.job_id);
    assert!(reloaded
        .heartbeat(&published.job_id, &claimed.claim_token, NOW + SECOND)
        .is_ok());
}

#[test]
fn a_cancelled_job_ignores_a_result_only_for_the_token_holder() {
    let dir = tempfile::tempdir().unwrap();
    let board = open_board(dir.path());
    let published = publish(&board, LABEL, dir.path());
    let claimed = claim(&board, &published.job_id, NOW);
    board.cancel_all().unwrap();
    let error = board
        .deliver(
            &published.job_id,
            &result("other", OUTCOME_COMPLETED, None),
            NOW,
        )
        .unwrap_err();
    assert!(matches!(session_error(&error), DomainError::Conflict(_)));
    let ignored = board
        .deliver(
            &published.job_id,
            &result(&claimed.claim_token, OUTCOME_COMPLETED, None),
            NOW,
        )
        .unwrap();
    assert_eq!(ignored.next, NEXT_IGNORED);
}

#[test]
fn a_host_that_lost_its_lease_cannot_heartbeat_or_deliver_before_the_sweep() {
    let dir = tempfile::tempdir().unwrap();
    let board = open_board(dir.path());
    let published = publish(&board, LABEL, dir.path());
    let claimed = claim(&board, &published.job_id, NOW);
    write_reply(dir.path(), VALID_REPLY);
    let late = NOW + (LEASE_SECONDS as i64 + 1) * SECOND;
    let delivered = board
        .deliver(
            &published.job_id,
            &result(&claimed.claim_token, OUTCOME_COMPLETED, None),
            late,
        )
        .unwrap_err();
    assert!(matches!(
        session_error(&delivered),
        DomainError::Conflict(_)
    ));
    let beat = board
        .heartbeat(&published.job_id, &claimed.claim_token, late)
        .unwrap_err();
    assert!(matches!(session_error(&beat), DomainError::Conflict(_)));
    let record = board.record(&published.job_id).unwrap();
    assert_eq!(record.phase, AgentJobPhase::Pending);
    assert!(record.resumed);
}

#[test]
fn a_resumed_claim_does_not_repeat_a_resume_note_the_prompt_already_carries() {
    let dir = tempfile::tempdir().unwrap();
    let board = open_board(dir.path());
    let mut template = sample_job(LABEL, dir.path());
    template.prompt = prompt_of(&format!(
        "{}{RESUME_HEADING}{RESUME_INSTRUCTION}",
        template.prompt.text
    ));
    let published = board
        .publish_or_attach(LABEL, AgentJobKind::Initial, template, NOW)
        .unwrap();
    claim(&board, &published.job_id, NOW);
    let lease = (LEASE_SECONDS as i64 + 1) * SECOND;
    board.sweep(NOW + lease).unwrap();
    let second = claim(&board, &published.job_id, NOW + lease);
    assert!(second.resumed);
    assert_eq!(second.job.prompt.text.matches(RESUME_HEADING).count(), 1);
}

#[test]
fn the_old_host_cannot_deliver_once_a_new_host_claimed_the_resumed_job() {
    let dir = tempfile::tempdir().unwrap();
    write_reply(dir.path(), VALID_REPLY);
    let board = open_board(dir.path());
    let published = publish(&board, LABEL, dir.path());
    let first = claim(&board, &published.job_id, NOW);
    let expiry = NOW + (LEASE_SECONDS as i64 + 1) * SECOND;
    board.sweep(expiry).unwrap();
    let second = claim(&board, &published.job_id, expiry);
    let error = board
        .deliver(
            &published.job_id,
            &result(&first.claim_token, OUTCOME_COMPLETED, None),
            expiry,
        )
        .unwrap_err();
    assert!(matches!(session_error(&error), DomainError::Conflict(_)));
    assert!(board
        .heartbeat(&published.job_id, &first.claim_token, expiry)
        .is_err());
    let accepted = board
        .deliver(
            &published.job_id,
            &result(&second.claim_token, OUTCOME_COMPLETED, None),
            expiry,
        )
        .unwrap();
    assert!(accepted.accepted && !accepted.duplicate);
}

#[test]
fn a_failed_job_refuses_a_late_result_from_its_old_host() {
    let dir = tempfile::tempdir().unwrap();
    let board = open_board(dir.path());
    let published = publish(&board, LABEL, dir.path());
    claim(&board, &published.job_id, NOW);
    let lease = (LEASE_SECONDS as i64 + 1) * SECOND;
    board.sweep(NOW + lease).unwrap();
    let second = claim(&board, &published.job_id, NOW + lease);
    board.sweep(NOW + 2 * lease).unwrap();
    assert_eq!(
        board.record(&published.job_id).unwrap().phase,
        AgentJobPhase::Done
    );
    let error = board
        .deliver(
            &published.job_id,
            &result(&second.claim_token, OUTCOME_COMPLETED, None),
            NOW + 2 * lease,
        )
        .unwrap_err();
    assert!(matches!(session_error(&error), DomainError::Conflict(_)));
}

#[test]
fn a_pending_job_unclaimed_cannot_be_delivered_and_a_cancel_after_done_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    write_reply(dir.path(), VALID_REPLY);
    let board = open_board(dir.path());
    let published = publish(&board, LABEL, dir.path());
    let error = board
        .deliver(&published.job_id, &result("", OUTCOME_COMPLETED, None), NOW)
        .unwrap_err();
    assert!(matches!(session_error(&error), DomainError::Conflict(_)));
    let claimed = claim(&board, &published.job_id, NOW);
    board
        .deliver(
            &published.job_id,
            &result(&claimed.claim_token, OUTCOME_COMPLETED, None),
            NOW,
        )
        .unwrap();
    assert_eq!(board.cancel_all().unwrap(), 0);
    assert_eq!(
        board.record(&published.job_id).unwrap().phase,
        AgentJobPhase::Done
    );
}

#[test]
fn consuming_a_done_job_marks_it_and_a_second_consume_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    write_reply(dir.path(), VALID_REPLY);
    let board = open_board(dir.path());
    let published = publish(&board, LABEL, dir.path());
    let claimed = claim(&board, &published.job_id, NOW);
    board
        .deliver(
            &published.job_id,
            &result(&claimed.claim_token, OUTCOME_COMPLETED, None),
            NOW,
        )
        .unwrap();
    assert_eq!(
        board.record(&published.job_id).unwrap().phase,
        AgentJobPhase::Done
    );
    board.consume(&published.job_id).unwrap();
    let once = board.record(&published.job_id).unwrap();
    board.consume(&published.job_id).unwrap();
    assert_eq!(board.record(&published.job_id).unwrap(), once);
    assert_eq!(once.phase, AgentJobPhase::Consumed);
}

#[test]
fn a_reload_after_a_restart_keeps_every_state_and_expires_a_stale_lease() {
    let dir = tempfile::tempdir().unwrap();
    write_reply(dir.path(), VALID_REPLY);
    let board = open_board(dir.path());
    let pending = publish(&board, "a", dir.path());
    let claimed_job = publish(&board, "b", dir.path());
    let done = publish(&board, "c", dir.path());
    let claimed = claim(&board, &claimed_job.job_id, NOW);
    let finished = claim(&board, &done.job_id, NOW);
    board
        .deliver(
            &done.job_id,
            &result(&finished.claim_token, OUTCOME_COMPLETED, None),
            NOW,
        )
        .unwrap();
    let reloaded = open_board(dir.path());
    let state_of = |id: &str| reloaded.record(id).unwrap().phase;
    assert_eq!(state_of(&pending.job_id), AgentJobPhase::Pending);
    assert_eq!(state_of(&claimed_job.job_id), AgentJobPhase::Claimed);
    assert_eq!(state_of(&done.job_id), AgentJobPhase::Done);
    let later = NOW + (LEASE_SECONDS as i64 + 1) * SECOND;
    assert!(reloaded
        .heartbeat(&claimed_job.job_id, &claimed.claim_token, later)
        .is_err());
    let record = reloaded.record(&claimed_job.job_id).unwrap();
    assert_eq!(record.phase, AgentJobPhase::Pending);
    assert!(record.resumed);
}

#[test]
fn cancelling_a_job_whose_claim_expired_and_a_claim_after_cancel_both_conflict() {
    let dir = tempfile::tempdir().unwrap();
    let board = open_board(dir.path());
    let published = publish(&board, LABEL, dir.path());
    claim(&board, &published.job_id, NOW);
    assert_eq!(board.cancel_all().unwrap(), 1);
    assert_eq!(board.cancel_all().unwrap(), 0);
    let error = board
        .claim(&published.job_id, &AgentClaimRequest::default(), NOW)
        .unwrap_err();
    assert!(matches!(session_error(&error), DomainError::Conflict(_)));
    assert!(!board.has_claimed());
    assert!(!board.sweep(NOW + 2 * CLAIM_TIMEOUT_MS).unwrap());
}

#[test]
fn a_job_file_is_compact_and_an_unchanged_job_is_not_written_again() {
    let dir = tempfile::tempdir().unwrap();
    let board = open_board(dir.path());
    let published = publish(&board, LABEL, dir.path());
    let file = dir.path().join(AGENT_JOBS_DIR).join("1.json");
    assert!(!std::fs::read_to_string(&file).unwrap().contains('\n'));
    assert!(!persist(&mut lock(&board.inner), 1).unwrap());
    let claimed = claim(&board, &published.job_id, NOW);
    assert!(!persist(&mut lock(&board.inner), 1).unwrap());
    let claimed_text = std::fs::read_to_string(&file).unwrap();
    board
        .heartbeat(&published.job_id, &claimed.claim_token, NOW + SECOND)
        .unwrap();
    board
        .heartbeat(&published.job_id, &claimed.claim_token, NOW + 2 * SECOND)
        .unwrap();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), claimed_text);
}

#[test]
fn consuming_twice_or_a_job_that_is_not_done_leaves_the_file_alone() {
    let dir = tempfile::tempdir().unwrap();
    write_reply(dir.path(), VALID_REPLY);
    let board = open_board(dir.path());
    let published = publish(&board, LABEL, dir.path());
    board.consume(&published.job_id).unwrap();
    assert_eq!(
        board.record(&published.job_id).unwrap().phase,
        AgentJobPhase::Pending
    );
    let claimed = claim(&board, &published.job_id, NOW);
    board
        .deliver(
            &published.job_id,
            &result(&claimed.claim_token, OUTCOME_COMPLETED, None),
            NOW,
        )
        .unwrap();
    board.consume(&published.job_id).unwrap();
    assert!(!persist(&mut lock(&board.inner), 1).unwrap());
    board.consume(&published.job_id).unwrap();
    assert!(!persist(&mut lock(&board.inner), 1).unwrap());
    assert_eq!(
        board.record(&published.job_id).unwrap().phase,
        AgentJobPhase::Consumed
    );
}

#[test]
fn a_compact_file_reloads_like_a_pretty_one() {
    let dir = tempfile::tempdir().unwrap();
    let board = open_board(dir.path());
    let published = publish(&board, LABEL, dir.path());
    let file = dir.path().join(AGENT_JOBS_DIR).join("1.json");
    let record = board.record(&published.job_id).unwrap();
    std::fs::write(&file, serde_json::to_string_pretty(&record).unwrap()).unwrap();
    let reloaded = open_board(dir.path());
    assert_eq!(reloaded.record(&published.job_id), Some(record));
}

#[test]
fn reopening_the_board_for_another_run_writes_its_first_job_again() {
    let first = tempfile::tempdir().unwrap();
    let second = tempfile::tempdir().unwrap();
    let board = open_board(first.path());
    publish(&board, LABEL, first.path());
    board.ensure_open(second.path(), NOW).unwrap();

    publish(&board, LABEL, first.path());

    assert!(second.path().join(AGENT_JOBS_DIR).join("1.json").is_file());
}

const HEARTBEATS: i64 = 20;
const HEARTBEAT_STEP_MS: i64 = 30 * SECOND;
const EXPECTED_JOB_FILE_WRITES: usize = 3;

fn file_changes(file: &Path, last: &mut String) -> usize {
    let text = std::fs::read_to_string(file).unwrap_or_default();
    let changed = text != *last;
    *last = text;
    usize::from(changed)
}

#[test]
fn a_claimed_job_that_heartbeats_twenty_times_writes_its_file_only_for_real_state_changes() {
    let dir = tempfile::tempdir().unwrap();
    write_reply(dir.path(), VALID_REPLY);
    let board = open_board(dir.path());
    let file = dir.path().join(AGENT_JOBS_DIR).join("1.json");
    let mut last = String::new();
    let published = publish(&board, LABEL, dir.path());
    let mut writes = file_changes(&file, &mut last);
    let claimed = claim(&board, &published.job_id, NOW);
    writes += file_changes(&file, &mut last);
    for beat in 1..=HEARTBEATS {
        board
            .heartbeat(
                &published.job_id,
                &claimed.claim_token,
                NOW + beat * HEARTBEAT_STEP_MS,
            )
            .unwrap();
        writes += file_changes(&file, &mut last);
    }
    board
        .deliver(
            &published.job_id,
            &result(&claimed.claim_token, OUTCOME_COMPLETED, None),
            NOW + (HEARTBEATS + 1) * HEARTBEAT_STEP_MS,
        )
        .unwrap();
    writes += file_changes(&file, &mut last);

    assert_eq!(writes, EXPECTED_JOB_FILE_WRITES);
}

const MINUTE: i64 = 60 * SECOND;
const LEASE_MS: i64 = LEASE_SECONDS as i64 * SECOND;

fn restarted_at(dir: &Path, now: i64) -> AgentBoard {
    let board = AgentBoard::default();
    board.ensure_open(dir, now).unwrap();
    board
}

fn claimed_job(dir: &Path) -> (AgentBoard, String, AgentClaim) {
    let board = open_board(dir);
    let published = publish(&board, LABEL, dir);
    let claimed = claim(&board, &published.job_id, NOW);
    (board, published.job_id, claimed)
}

#[test]
fn a_host_alive_across_a_long_restart_keeps_its_job_by_heartbeating_again() {
    let dir = tempfile::tempdir().unwrap();
    let (_, job_id, claimed) = claimed_job(dir.path());
    let restart = NOW + 10 * MINUTE;
    let after = restarted_at(dir.path(), restart);

    assert!(!after.sweep(restart + LEASE_MS - 1).unwrap());
    after
        .heartbeat(&job_id, &claimed.claim_token, restart + LEASE_MS - SECOND)
        .unwrap();

    let record = after.record(&job_id).unwrap();
    assert_eq!(
        (record.phase, record.resumed),
        (AgentJobPhase::Claimed, false)
    );
}

#[test]
fn a_host_dead_before_or_during_a_restart_is_detected_one_lease_after_the_restart() {
    let dir = tempfile::tempdir().unwrap();
    let (_, job_id, _) = claimed_job(dir.path());
    let restart = NOW + 10 * MINUTE;
    let after = restarted_at(dir.path(), restart);

    assert!(!after.sweep(restart + LEASE_MS - 1).unwrap());
    assert!(after.sweep(restart + LEASE_MS).unwrap());

    let record = after.record(&job_id).unwrap();
    assert_eq!(
        (record.phase, record.resumed),
        (AgentJobPhase::Pending, true)
    );
}

#[test]
fn a_second_restart_gives_a_new_full_lease_and_a_dead_host_still_fails_the_job_twice_interrupted() {
    let dir = tempfile::tempdir().unwrap();
    let (_, job_id, _) = claimed_job(dir.path());
    let first = NOW + MINUTE;
    drop(restarted_at(dir.path(), first));
    let second = first + MINUTE;
    let after = restarted_at(dir.path(), second);

    assert!(!after.sweep(second + LEASE_MS - 1).unwrap());
    assert!(after.sweep(second + LEASE_MS).unwrap());
    assert_eq!(after.record(&job_id).unwrap().phase, AgentJobPhase::Pending);
    let reclaimed = claim(&after, &job_id, second + LEASE_MS);
    assert!(reclaimed.resumed);
    assert!(after.sweep(second + 2 * LEASE_MS).unwrap());
    let record = after.record(&job_id).unwrap();
    assert_eq!(record.phase, AgentJobPhase::Done);
    assert_eq!(
        record.verdict,
        Some(AgentVerdict::Failed(REASON_INTERRUPTED_TWICE.to_string()))
    );
}

#[test]
fn a_job_past_its_session_limit_at_restart_is_re_pended_as_before_not_failed() {
    let dir = tempfile::tempdir().unwrap();
    let (_, job_id, _) = claimed_job(dir.path());
    let limit =
        i64::from(sample_job(LABEL, dir.path()).timeout_minutes) * MINUTE + SESSION_GRACE_MS;
    let restart = NOW + limit + SECOND;
    let after = restarted_at(dir.path(), restart);

    assert!(after.sweep(restart).unwrap());

    let record = after.record(&job_id).unwrap();
    assert_eq!(
        (record.phase, record.resumed),
        (AgentJobPhase::Pending, true)
    );
    assert_eq!(record.verdict, None);
}

#[test]
fn a_consumed_job_is_still_stored_as_done_plus_consumed() {
    let job = serde_json::to_string(&sample_job(LABEL, Path::new("run"))).unwrap();
    let stored =
        r#"{"job":JOB,"state":"done","created_ms":1,"consumed":true}"#.replace("JOB", &job);
    let record: AgentJobRecord = serde_json::from_str(&stored).unwrap();
    assert_eq!(record.phase, AgentJobPhase::Consumed);
    let written = serde_json::to_value(&record).unwrap();
    assert_eq!(written["state"], "done");
    assert_eq!(written["consumed"], true);
    assert!(written.get("phase").is_none());
}
