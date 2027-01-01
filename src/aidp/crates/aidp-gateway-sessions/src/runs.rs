//! Best-effort link between a gateway session and the run it drives.
//! Matches on the run id captured from the session stream, by primary key in the state database.

use crate::models::constants::run_event::EVENT_TICKET_KEY;
use crate::models::current_gate::CurrentGate;
use crate::models::run_lookup::RunLookup;
use crate::models::run_stage_view::RunStageView;
use crate::models::run_view::RunView;
use crate::vault_database::database_of_vault;
use aidp_core::models::enums::run_status::RunStatus;
use aidp_core::models::run_state::{RunState, StageStatus};
use aidp_core::run::{read_resume_anchor, ResumeAnchor, WORKFLOW_RESULT_FILE};
use aidp_gateway_base::models::aidp_command::AidpCommand;
use aidp_gateway_base::models::enums::native_stage_status::NativeStageStatus;
use aidp_util::paths::same_path;
use aidp_util::text::LONG_CODE_FENCE;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub(crate) const SESSION_RUN_EVENT: &str = "session.run";
const TRUNCATION_MARKER: &str = "\n\n[... tronqué]";

/// How a session was linked to its run, serialised as the `match.by` wire value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MatchBy {
    RunId,
}

impl MatchBy {
    fn as_str(&self) -> &'static str {
        match self {
            MatchBy::RunId => "run_id",
        }
    }
}

/// A resolved vault run.
pub struct RunRef {
    pub run_id: String,
    pub repo: String,
    pub feature: String,
    pub run_dir: PathBuf,
    pub workspace_root: String,
    pub started_at: String,
    pub workflow_run_id: Option<String>,
}

struct Candidate {
    run_ref: RunRef,
    started_at_parsed: Option<chrono::DateTime<chrono::FixedOffset>>,
}

/// The stored state of the run whose directory is `run_dir`, or `None` when the database holds
/// no such run.
pub fn read_run_state(run_dir: &Path) -> Option<RunState> {
    let database = database_of_vault(run_dir)?;
    aidp_core::run::find_by_dir(&database, run_dir)
        .ok()
        .flatten()
        .map(|record| record.state)
}

/// Read `path` as UTF-8 text, at most `max_bytes` of it.
/// Invalid UTF-8 from a mid-character cut is lossily repaired.
fn read_bounded(path: &Path, max_bytes: usize) -> Option<String> {
    let mut bytes = aidp_util::fs::read_prefix(path, max_bytes as u64 + 1).ok()?;
    if bytes.len() <= max_bytes {
        return String::from_utf8(bytes).ok();
    }
    bytes.truncate(max_bytes);
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

fn candidate_of(state: RunState) -> Option<Candidate> {
    let (repo, feature) = (state.repo?, state.feature?);
    let started_at_parsed = chrono::DateTime::parse_from_rfc3339(&state.started_at).ok();
    Some(Candidate {
        run_ref: RunRef {
            run_id: state.run_id,
            repo,
            feature,
            run_dir: state.run_dir,
            workspace_root: state.workspace_root.to_string_lossy().into_owned(),
            started_at: state.started_at,
            workflow_run_id: state.workflow_run_id,
        },
        started_at_parsed,
    })
}

/// Run of the session's workspace matched by exact run id, a primary-key lookup (the Workflow
/// run id falls back to its own index).
fn resolve_candidate(cwd: &str, wanted: Option<&str>) -> Option<Candidate> {
    let wanted = wanted?;
    let anchor = aidp_core::vault::resolve_global()
        .map(|vault| vault.root)
        .unwrap_or_else(|| PathBuf::from(cwd));
    let database = database_of_vault(&anchor)?;
    let record = aidp_core::run::find(&database, wanted)
        .ok()
        .flatten()
        .or_else(|| {
            aidp_core::run::find_by_workflow_run_id(&database, wanted)
                .ok()
                .flatten()
        })?;
    candidate_of(record.state).filter(|c| same_path(&c.run_ref.workspace_root, cwd))
}

/// The key of the ticket a run directory `<vault>/Pipelines/<repo>/<ticket>/<run>` belongs to.
pub fn ticket_key_of_run_dir(run_dir: &Path) -> Option<String> {
    let key = run_dir.parent()?.file_name()?;
    Some(key.to_string_lossy().into_owned())
}

/// Resolve the vault run a session is driving.
/// Pass the record's captured run id; without one the session is not linked to a run.
pub fn resolve_run(cwd: &str, workflow_run_id: Option<&str>) -> Option<RunRef> {
    resolve_candidate(cwd, workflow_run_id).map(|c| c.run_ref)
}

/// Map a stage status to its normalised value (`in_progress` becomes running, `success` done).
pub fn stage_status(status: StageStatus) -> NativeStageStatus {
    match status {
        StageStatus::Pending => NativeStageStatus::Pending,
        StageStatus::InProgress => NativeStageStatus::Running,
        StageStatus::Success => NativeStageStatus::Done,
        StageStatus::Cancel => NativeStageStatus::Cancelled,
        StageStatus::Skipped => NativeStageStatus::Skipped,
    }
}

/// The gate a run is stopped at when only `workflow-result.json` reports it.
/// Any read or parse error yields `None`.
fn unpersisted_anchor_gate(run_dir: &Path, run_state: &RunState) -> Option<ResumeAnchor> {
    let has_workflow_run_id = run_state
        .workflow_run_id
        .as_deref()
        .is_some_and(|id| !id.is_empty());
    if has_workflow_run_id {
        return None;
    }
    read_resume_anchor(run_dir)
        .ok()
        .flatten()
        .filter(|anchor| anchor.pending_gate.is_some())
}

/// `currentGate` payload for a gate whose resume anchor was never persisted.
fn unpersisted_gate_payload(
    run_dir: &Path,
    run_state: &RunState,
    anchor: ResumeAnchor,
) -> CurrentGate {
    let result_path = run_dir.join(WORKFLOW_RESULT_FILE);
    let resume_command =
        AidpCommand::record_resume_from_result(&run_state.run_id, &result_path).to_string();
    CurrentGate::unpersisted(anchor.pending_gate, anchor.workflow_run_id, resume_command)
}

/// [`run_view`] as the payload the HTTP layer serves.
pub fn normalize(run_dir: &Path) -> Option<Value> {
    run_view(run_dir).map(|view| json!(view))
}

/// Re-read the stored state of the run in `run_dir`.
pub fn run_view(run_dir: &Path) -> Option<RunView> {
    let state = read_run_state(run_dir)?;

    let mut stages = Vec::with_capacity(state.stages.len());
    let mut done_count = 0usize;
    let mut any_running = false;
    let mut normalized_all_terminal = true;
    let mut any_done = false;
    for stage in &state.stages {
        let status = stage_status(stage.status);
        if status == NativeStageStatus::Done {
            done_count += 1;
            any_done = true;
        }
        if status == NativeStageStatus::Running {
            any_running = true;
        }
        if !(status.is_settled() || status == NativeStageStatus::Cancelled) {
            normalized_all_terminal = false;
        }
        stages.push(RunStageView {
            duration_ms: stage.duration_ms,
            ended_at: stage.finished_at.clone(),
            name: stage.name.clone(),
            stage_dir: stage.stage_dir.to_string_lossy().into_owned(),
            started_at: stage.started_at.clone(),
            status: status.as_str(),
            tokens_used: stage.tokens_used,
        });
    }

    let pending_gate = state.pending_gate.as_deref().filter(|s| !s.is_empty());
    let last_workflow_status = state.last_workflow_status.as_deref();

    let unpersisted_anchor = if pending_gate.is_none() {
        unpersisted_anchor_gate(run_dir, &state)
    } else {
        None
    };

    let status = if pending_gate.is_some() || unpersisted_anchor.is_some() {
        RunStatus::Paused
    } else if last_workflow_status == Some("failed") {
        RunStatus::Failed
    } else if any_running {
        RunStatus::Running
    } else if normalized_all_terminal && any_done {
        RunStatus::Done
    } else {
        RunStatus::Pending
    };

    let current_gate = match (pending_gate, unpersisted_anchor) {
        (Some(stage), _) => Some(CurrentGate::persisted(stage)),
        (None, Some(anchor)) => Some(unpersisted_gate_payload(run_dir, &state, anchor)),
        (None, None) => None,
    };

    Some(RunView {
        current_gate,
        done_count,
        feature: state.feature,
        pipeline_id: state.pipeline_id,
        repo: state.repo,
        run_dir: run_dir.to_string_lossy().into_owned(),
        run_id: state.run_id,
        stage_count: stages.len(),
        stages,
        started_at: state.started_at,
        status: status.as_str(),
        workflow_run_id: state.workflow_run_id,
        workspace_root: state.workspace_root.to_string_lossy().into_owned(),
    })
}

/// Resolve then normalise a session's run; the function the HTTP route calls.
pub fn for_session_with_run_id(session: RunLookup<'_>) -> Option<Value> {
    let candidate = resolve_candidate(session.cwd, session.workflow_run_id)?;
    let delta_seconds = candidate
        .started_at_parsed
        .zip(chrono::DateTime::parse_from_rfc3339(session.started_at).ok())
        .map(|(run_ts, session_ts)| (run_ts - session_ts).num_seconds());

    let mut normalized = normalize(&candidate.run_ref.run_dir)?;
    if let Value::Object(ref mut m) = normalized {
        m.insert("sessionId".to_string(), json!(session.session_id));
        m.insert(
            "match".to_string(),
            json!({ "by": MatchBy::RunId.as_str(), "deltaSeconds": delta_seconds }),
        );
    }
    Some(normalized)
}

/// Context gathered from a previous run's vault directory for a chained session's prompt.
#[derive(Debug, Clone, Default)]
pub struct ChainArtefacts {
    pub run_id: String,
    pub feature: String,
    pub pipeline_id: String,
    /// (stage name, summary text), in run-state order, skipping empty summaries.
    pub stage_summaries: Vec<(String, String)>,
    /// (relative label like `plan/plan.md`, file body), in allowlist order.
    pub documents: Vec<(String, String)>,
}

/// Allowlisted basenames read from each stage directory, in priority order.
/// `plan.json` is excluded: `plan.md` is its readable twin.
const CHAIN_DOC_BASENAMES: [&str; 4] = ["study.md", "plan.md", "context.md", "exploration.md"];

/// Read a run directory into a `ChainArtefacts` bundle, in stored-state order.
/// Returns `None` when the run state is unreadable; unreadable files are skipped.
pub fn read_chain_artefacts(run_dir: &Path) -> Option<ChainArtefacts> {
    let state = read_run_state(run_dir)?;

    let mut stage_summaries = Vec::new();
    let mut documents = Vec::new();

    for stage in &state.stages {
        let name = stage.name.clone();

        if let Some(summary) = stage.summary.as_deref() {
            let trimmed = summary.trim();
            if !trimmed.is_empty() {
                stage_summaries.push((name.clone(), trimmed.to_string()));
            }
        }

        if stage.stage_dir.as_os_str().is_empty() {
            continue;
        }
        let stage_dir = if stage.stage_dir.is_absolute() {
            stage.stage_dir.clone()
        } else {
            run_dir.join(&stage.stage_dir)
        };
        for basename in CHAIN_DOC_BASENAMES {
            let path = stage_dir.join(basename);
            if let Some(body) = read_bounded(&path, CHAIN_DOC_MAX_CHARS * 4) {
                documents.push((format!("{name}/{basename}"), body));
            }
        }
    }

    Some(ChainArtefacts {
        run_id: state.run_id,
        feature: state.feature.unwrap_or_default(),
        pipeline_id: state.pipeline_id,
        stage_summaries,
        documents,
    })
}

/// Hard budget for one injected document body, in characters.
pub const CHAIN_DOC_MAX_CHARS: usize = 8_000;
/// Hard budget for the whole assembled context block, in characters.
pub const CHAIN_BLOCK_MAX_CHARS: usize = 24_000;

/// Truncate `s` to at most `max` characters (never bytes, to respect char boundaries).
fn truncate_chars(s: &str, max: usize) -> String {
    aidp_util::text::ellipsize(s, max, TRUNCATION_MARKER)
}

/// Render `a` into the markdown block injected into a chained prompt.
/// Returns an empty string when there is nothing to inject.
pub fn build_context_block(a: &ChainArtefacts) -> String {
    if a.stage_summaries.is_empty() && a.documents.is_empty() {
        return String::new();
    }

    let mut out = String::new();
    out.push_str("## Contexte du run précédent\n");
    out.push_str(&format!(
        "Run `{}` — pipeline `{}`, feature `{}`.\n",
        a.run_id, a.pipeline_id, a.feature
    ));

    if !a.stage_summaries.is_empty() {
        out.push_str("\n### Résumés par étape\n");
        for (stage, summary) in &a.stage_summaries {
            out.push_str(&format!("- **{stage}** — {summary}\n"));
        }
    }

    let mut left = a.documents.len();
    for (label, body) in &a.documents {
        let share = CHAIN_BLOCK_MAX_CHARS.saturating_sub(out.chars().count()) / left;
        left -= 1;
        let open = format!("\n### {label}\n{LONG_CODE_FENCE}\n");
        let close = format!("\n{LONG_CODE_FENCE}\n");
        let around = [open.as_str(), close.as_str(), TRUNCATION_MARKER];
        let room = share.saturating_sub(around.iter().map(|part| part.chars().count()).sum());
        if room == 0 {
            continue;
        }
        out.push_str(&open);
        out.push_str(&truncate_chars(body, room.min(CHAIN_DOC_MAX_CHARS)));
        out.push_str(&close);
    }

    truncate_chars(&out, CHAIN_BLOCK_MAX_CHARS)
}

/// The run's non-empty `pending_gate`, or `None` (also when the state is unreadable).
pub fn pending_gate_stage(run_dir: &Path) -> Option<String> {
    read_run_state(run_dir)?
        .pending_gate
        .filter(|stage| !stage.is_empty())
}

/// `true` when the run under `run_dir` has a non-empty `pending_gate`.
/// `false` when the state cannot be read.
pub fn run_is_gate_blocked(run_dir: &Path) -> bool {
    pending_gate_stage(run_dir).is_some()
}

/// Snapshot of one running session's run, used by `start_watcher` to detect changes.
struct WatchState {
    run_dir: PathBuf,
    revision: Option<i64>,
    stages: Vec<(String, String)>,
    current_gate: Value,
}

/// Delay between two watcher passes.
const WATCHER_POLL_INTERVAL: Duration = Duration::from_secs(5);

/// Wait before rescanning the vault after a session's first miss.
const NEGATIVE_CACHE_INITIAL_TTL: Duration = Duration::from_secs(10);

/// Longest wait between two vault scans for a session that has no run.
const NEGATIVE_CACHE_MAX_TTL: Duration = Duration::from_secs(300);

/// A session whose vault scan found no run: when to rescan, and the miss count.
struct NegativeEntry {
    next_check: Instant,
    misses: u32,
}

/// Wait after the `misses`-th empty scan: the initial TTL doubled per miss, capped.
fn negative_cache_ttl(misses: u32) -> Duration {
    let doublings = misses.saturating_sub(1);
    let factor = 1u32.checked_shl(doublings).unwrap_or(u32::MAX);
    NEGATIVE_CACHE_INITIAL_TTL
        .saturating_mul(factor)
        .min(NEGATIVE_CACHE_MAX_TTL)
}

/// Spawn a detached thread polling each running session's vault run.
/// It emits `session.run` on the bus when a run changes and never panics.
pub fn start_watcher(
    sessions: Arc<crate::sessions::SessionManager>,
    bus: Arc<aidp_gateway_base::bus::Bus>,
    shutdown: Arc<aidp_gateway_base::shutdown::Shutdown>,
) {
    std::thread::spawn(move || {
        let _loop_guard =
            aidp_gateway_base::threads::enter_loop(aidp_gateway_base::threads::RUNS_WATCHER);
        let mut cache: HashMap<String, WatchState> = HashMap::new();
        let mut misses: HashMap<String, NegativeEntry> = HashMap::new();
        loop {
            if shutdown.is_set() {
                break;
            }
            if !shutdown.sleep(WATCHER_POLL_INTERVAL) {
                break;
            }
            aidp_gateway_base::threads::guarded(aidp_gateway_base::threads::RUNS_WATCHER, || {
                watch_running_sessions(&sessions, &bus, &mut cache, &mut misses);
            });
        }
    });
}

/// One watcher pass: forget finished sessions, emit `session.run` for changed runs.
fn watch_running_sessions(
    sessions: &crate::sessions::SessionManager,
    bus: &aidp_gateway_base::bus::Bus,
    cache: &mut HashMap<String, WatchState>,
    misses: &mut HashMap<String, NegativeEntry>,
) {
    let running = sessions.live();
    let running_ids: std::collections::HashSet<String> =
        running.iter().map(|record| record.id.clone()).collect();
    cache.retain(|id, _| running_ids.contains(id));
    misses.retain(|id, _| running_ids.contains(id));

    for rec in &running {
        let Some(run_dir) = locate_run_dir(rec, cache, misses, Instant::now()) else {
            continue;
        };

        let revision = database_of_vault(&run_dir).and_then(|database| {
            aidp_core::run::revision_by_dir(&database, &run_dir)
                .ok()
                .flatten()
        });

        let prev = cache.get(&rec.id);
        let unchanged_revision =
            matches!((prev.and_then(|p| p.revision), revision), (Some(a), Some(b)) if a == b);
        if prev.is_some() && unchanged_revision {
            continue;
        }

        let Some(view) = run_view(&run_dir) else {
            continue;
        };

        let stages: Vec<(String, String)> = view
            .stages
            .iter()
            .map(|stage| (stage.name.clone(), stage.status.to_string()))
            .collect();
        let current_gate = json!(view.current_gate);

        let changed = match prev {
            None => true,
            Some(p) => p.stages != stages || p.current_gate != current_gate,
        };

        if changed {
            let running_stage = stages
                .iter()
                .find(|(_, st)| st == NativeStageStatus::Running.as_str());
            let stage_name = running_stage.map(|(n, _)| n.clone());
            let stage_status = running_stage.map(|(_, st)| st.clone());
            bus.emit(
                SESSION_RUN_EVENT,
                json!({
                    "sessionId": rec.id,
                    "runId": view.run_id,
                    EVENT_TICKET_KEY: view.feature,
                    "status": view.status,
                    "stage": stage_name,
                    "stageStatus": stage_status,
                    "doneCount": view.done_count,
                    "stageCount": view.stage_count,
                    "currentGate": current_gate,
                }),
            );
        }

        cache.insert(
            rec.id.clone(),
            WatchState {
                run_dir,
                revision,
                stages,
                current_gate,
            },
        );
    }
}

/// Run dir of `record`: the cached one, else a vault scan outside its miss window.
/// A miss escalates the window; a hit clears it.
fn locate_run_dir(
    record: &aidp_gateway_base::models::session_record::SessionRecord,
    cache: &HashMap<String, WatchState>,
    misses: &mut HashMap<String, NegativeEntry>,
    now: Instant,
) -> Option<PathBuf> {
    if let Some(state) = cache.get(&record.id) {
        return Some(state.run_dir.clone());
    }
    if misses
        .get(&record.id)
        .is_some_and(|entry| now < entry.next_check)
    {
        return None;
    }
    match resolve_run(&record.cwd, record.workflow_run_id.as_deref()) {
        Some(resolved) => {
            misses.remove(&record.id);
            Some(resolved.run_dir)
        }
        None => {
            let entry = misses.entry(record.id.clone()).or_insert(NegativeEntry {
                next_check: now,
                misses: 0,
            });
            entry.misses = entry.misses.saturating_add(1);
            entry.next_check = now + negative_cache_ttl(entry.misses);
            None
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/runs_tests.rs"]
mod tests;
