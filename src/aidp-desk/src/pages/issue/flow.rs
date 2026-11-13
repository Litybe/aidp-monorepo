//! Flow timeline logic (ports of `flowTimeline.ts`, `flowJobs.ts`, `lib/status.ts`): phases as jobs,
//! sessions / runs of a flow. Pure, no UI.
use crate::api::types::issue::{IssueFlow, IssueRun};
use crate::api::types::{StepDef, StepState};
use crate::format::parse_rfc3339;
use crate::ui::Tone;
use std::collections::{HashMap, HashSet};

/// The six states the UI draws, whatever the source (step, job, flow, ticket).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IconStatus {
    Success,
    Failure,
    Running,
    Pending,
    Skipped,
    Human,
}

impl IconStatus {
    pub fn label(self) -> &'static str {
        match self {
            IconStatus::Success => "réussi",
            IconStatus::Failure => "échec",
            IconStatus::Running => "en cours",
            IconStatus::Pending => "en attente",
            IconStatus::Skipped => "ignoré",
            IconStatus::Human => "action humaine",
        }
    }
    pub fn tone(self) -> Tone {
        match self {
            IconStatus::Success => Tone::Ok,
            IconStatus::Failure => Tone::Danger,
            IconStatus::Running => Tone::Warn,
            IconStatus::Pending | IconStatus::Skipped => Tone::Muted,
            IconStatus::Human => Tone::Human,
        }
    }
}

pub fn step_icon(status: &str) -> IconStatus {
    match status {
        "done" => IconStatus::Success,
        "failed" | "escalated" => IconStatus::Failure,
        "running" | "waiting_external" => IconStatus::Running,
        "waiting_human" => IconStatus::Human,
        "skipped" => IconStatus::Skipped,
        _ => IconStatus::Pending,
    }
}

pub fn flow_icon(status: &str) -> IconStatus {
    match status {
        "done" | "completed" => IconStatus::Success,
        "failed" | "escalated" | "aborted" => IconStatus::Failure,
        "running" | "pausing" | "waiting_external" => IconStatus::Running,
        "waiting_human" => IconStatus::Human,
        _ => IconStatus::Pending,
    }
}

pub fn step_label(status: &str) -> &str {
    match status {
        "pending" => "à venir",
        "running" => "en cours",
        "waiting_human" => "attend une décision",
        "waiting_external" => "attend un hôte",
        "done" => "fait",
        "skipped" => "passée",
        "failed" => "échec",
        "escalated" => "escaladée",
        s => s,
    }
}

pub fn flow_label(status: &str) -> &str {
    match status {
        "running" => "en cours",
        "paused" => "en pause",
        "pausing" => "mise en pause",
        "waiting_human" => "attend une décision",
        "waiting_external" => "attend un hôte",
        "done" => "terminé",
        "failed" => "échec",
        "escalated" => "escaladé",
        "aborted" => "abandonné",
        s => s,
    }
}

/// Header pill of a live or dead flow (`FLOW_PILL`): label + tone. `None` for done / unknown.
pub fn flow_pill(status: &str) -> Option<(&'static str, Tone)> {
    Some(match status {
        "running" => ("en cours", Tone::Accent),
        "pausing" => ("mise en pause", Tone::Muted),
        "paused" => ("en pause", Tone::Muted),
        "waiting_human" => ("décision attendue", Tone::Warn),
        "waiting_external" => ("attend un hôte", Tone::Muted),
        "failed" => ("échec", Tone::Danger),
        "escalated" => ("escaladé", Tone::Danger),
        "aborted" => ("interrompu", Tone::Danger),
        _ => return None,
    })
}

pub const ACTIVE_FLOW: [&str; 4] = ["running", "pausing", "waiting_human", "waiting_external"];

pub fn is_active(status: &str) -> bool {
    ACTIVE_FLOW.contains(&status)
}

#[derive(Debug, Clone)]
pub struct TimelineStep<'a> {
    pub id: &'a str,
    pub kind: &'a str,
    pub state: Option<&'a StepState>,
    pub status: &'a str,
    pub iteration: u32,
    pub tokens: Option<f64>,
}

#[derive(Debug, Clone)]
pub struct TimelinePhase<'a> {
    pub phase: String,
    pub steps: Vec<TimelineStep<'a>>,
}

const NO_PHASE: &str = "Sans phase";

fn flatten<'a>(steps: &'a [StepDef], out: &mut Vec<&'a StepDef>) {
    for s in steps {
        out.push(s);
        flatten(&s.body, out);
    }
}

fn tokens_of(state: Option<&StepState>) -> Option<f64> {
    let o = &state?.outputs;
    let v = o
        .get("tokens")
        .filter(|v| !v.is_null())
        .or_else(|| o.get("total_tokens"))?;
    v.as_f64()
}

/// Steps of the frozen definition grouped by phase, in definition order. A step without a phase joins its previous step's.
pub fn build_timeline(flow: &IssueFlow) -> Vec<TimelinePhase<'_>> {
    let mut phases: Vec<TimelinePhase> = Vec::new();
    let mut previous = NO_PHASE.to_string();
    let mut all = Vec::new();
    flatten(&flow.def.steps, &mut all);
    for def in all {
        let state = flow.steps.get(&def.id);
        let member_phase = || {
            let mut m = Vec::new();
            flatten(&def.body, &mut m);
            m.iter().find_map(|d| d.phase.clone())
        };
        let phase = def
            .phase
            .clone()
            .or_else(|| state.and_then(|s| s.phase.clone()))
            .or_else(member_phase)
            .unwrap_or_else(|| previous.clone());
        previous = phase.clone();
        let step = TimelineStep {
            id: &def.id,
            kind: def.kind.as_deref().unwrap_or(""),
            state,
            status: state.map_or("pending", |s| s.status.as_str()),
            iteration: state.map_or(0, |s| s.iteration),
            tokens: tokens_of(state),
        };
        match phases.iter_mut().find(|p| p.phase == phase) {
            Some(g) => g.steps.push(step),
            None => phases.push(TimelinePhase {
                phase,
                steps: vec![step],
            }),
        }
    }
    phases
}

/// A step of a job; `parent` is the loop (or other container) step it belongs to.
#[derive(Debug, Clone)]
pub struct JobStep<'a> {
    pub step: TimelineStep<'a>,
    pub parent: Option<&'a str>,
    /// Number of steps the container holds (0 for a plain step).
    pub children: usize,
}

/// A job is one `phase` of the flow, like a job of a workflow run.
#[derive(Debug, Clone)]
pub struct Job<'a> {
    pub id: String,
    pub steps: Vec<JobStep<'a>>,
    pub status: IconStatus,
    pub started_at: Option<&'a str>,
    pub ended_at: Option<&'a str>,
    pub finished: usize,
    pub has_current: bool,
}

fn parents<'a>(steps: &'a [StepDef], parent: Option<&'a str>, out: &mut HashMap<&'a str, &'a str>) {
    for s in steps {
        if let Some(p) = parent {
            out.insert(&s.id, p);
        }
        parents(&s.body, Some(&s.id), out);
    }
}

fn count_body(steps: &[StepDef], id: &str) -> usize {
    for s in steps {
        if s.id == id {
            return s.body.len();
        }
        let inner = count_body(&s.body, id);
        if inner > 0 {
            return inner;
        }
    }
    0
}

/// Status of a job from its steps: a failure wins, then a human wait, then a live step.
pub fn job_status(steps: &[&TimelineStep], current: Option<&str>) -> IconStatus {
    let any = |f: &dyn Fn(&str) -> bool| steps.iter().any(|s| f(s.status));
    let all = |f: &dyn Fn(&str) -> bool| steps.iter().all(|s| f(s.status));
    if any(&|s| s == "failed" || s == "escalated") {
        return IconStatus::Failure;
    }
    if any(&|s| s == "waiting_human") {
        return IconStatus::Human;
    }
    if any(&|s| s == "running" || s == "waiting_external") {
        return IconStatus::Running;
    }
    if !steps.is_empty() && all(&|s| s == "skipped") {
        return IconStatus::Skipped;
    }
    if !steps.is_empty() && all(&|s| s == "done" || s == "skipped") {
        return IconStatus::Success;
    }
    if all(&|s| s == "pending") {
        return IconStatus::Pending;
    }
    if steps.iter().any(|s| Some(s.id) == current) {
        IconStatus::Running
    } else {
        IconStatus::Pending
    }
}

fn extreme<'a>(it: impl Iterator<Item = &'a str>, newest: bool) -> Option<&'a str> {
    it.filter_map(|s| parse_rfc3339(s).map(|t| (t, s)))
        .reduce(|a, b| if (a.0 <= b.0) != newest { a } else { b })
        .map(|x| x.1)
}

/// The phases of the flow as jobs, in definition order, with loop members flagged.
pub fn build_jobs(flow: &IssueFlow) -> Vec<Job<'_>> {
    let mut owner = HashMap::new();
    parents(&flow.def.steps, None, &mut owner);
    let current = flow.current.as_deref();
    build_timeline(flow)
        .into_iter()
        .map(|phase| {
            let steps: Vec<JobStep> = phase
                .steps
                .into_iter()
                .map(|step| JobStep {
                    parent: owner.get(step.id).copied(),
                    children: count_body(&flow.def.steps, step.id),
                    step,
                })
                .collect();
            let refs: Vec<&TimelineStep> = steps.iter().map(|s| &s.step).collect();
            let st = |f: fn(&StepState) -> Option<&str>| {
                steps
                    .iter()
                    .filter_map(move |s| s.step.state.and_then(f))
                    .filter(|v| !v.is_empty())
            };
            let started = extreme(st(|s| s.started_at.as_deref()), false);
            let ended = extreme(st(|s| s.finished_at.as_deref()), true);
            let finished = steps
                .iter()
                .filter(|s| s.step.status == "done" || s.step.status == "skipped")
                .count();
            // A job nothing runs in has stopped: its clock ends at its last finished step.
            let open = steps.iter().any(|s| {
                matches!(
                    s.step.status,
                    "running" | "waiting_external" | "waiting_human"
                )
            });
            Job {
                id: phase.phase,
                status: job_status(&refs, current),
                started_at: started,
                ended_at: if open { None } else { ended },
                finished,
                has_current: steps.iter().any(|s| Some(s.step.id) == current),
                steps,
            }
        })
        .collect()
}

/// The job opened first: the one holding the current step, else the first failure, else the last started.
pub fn default_job<'a>(jobs: &'a [Job]) -> Option<&'a str> {
    if let Some(j) = jobs.iter().find(|j| j.has_current) {
        return Some(&j.id);
    }
    if let Some(j) = jobs.iter().find(|j| j.status == IconStatus::Failure) {
        return Some(&j.id);
    }
    jobs.iter()
        .rfind(|j| j.status != IconStatus::Pending)
        .or(jobs.first())
        .map(|j| j.id.as_str())
}

/// The step is a human gate: waiting for a decision, or defined with a human kind.
pub fn is_human_step(step: &TimelineStep) -> bool {
    let k = step.kind.to_lowercase();
    step.status == "waiting_human"
        || k.contains("human")
        || k.contains("approval")
        || k.contains("gate")
}

/// Open by default: a failed step, and the one the flow is on.
pub fn default_open(step: &TimelineStep, current: Option<&str>) -> bool {
    step.status == "failed"
        || step.status == "escalated"
        || (Some(step.id) == current && step.status != "pending")
}

/// The run id (native pipeline run or session) of the last effect `<step>:…` of a step.
pub fn session_of_step<'a>(flow: &'a IssueFlow, step: &str) -> Option<&'a str> {
    let prefix = format!("{step}:");
    flow.sessions
        .0
        .iter()
        .rfind(|(e, _)| e.starts_with(&prefix))
        .map(|(_, id)| id.as_str())
}

/// Every distinct run id the step started (one per iteration), oldest first.
pub fn runs_of_step<'a>(flow: &'a IssueFlow, step: &str) -> Vec<&'a str> {
    let prefix = format!("{step}:");
    let mut seen = HashSet::new();
    flow.sessions
        .0
        .iter()
        .filter(|(e, _)| e.starts_with(&prefix))
        .map(|(_, id)| id.as_str())
        .filter(|id| seen.insert(*id))
        .collect()
}

/// Every distinct run id the flow started, oldest first.
pub fn run_ids_of(flow: &IssueFlow) -> Vec<String> {
    let mut seen = HashSet::new();
    flow.sessions
        .0
        .iter()
        .filter(|(_, id)| seen.insert(id.as_str()))
        .map(|(_, id)| id.clone())
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionRef {
    pub id: String,
    /// Step that started it (`<step>:<iteration>:start_pipeline`).
    pub step: String,
    pub iteration: u32,
}

/// Sessions of the flow run, the current step's first, then the newest.
pub fn session_refs(flow: &IssueFlow) -> Vec<SessionRef> {
    let mut seen = HashSet::new();
    let mut refs: Vec<SessionRef> = Vec::new();
    for (effect, id) in &flow.sessions.0 {
        if !seen.insert(id.as_str()) {
            continue;
        }
        let mut parts = effect.split(':');
        let step = parts.next().unwrap_or(effect).to_string();
        let iteration = parts
            .next()
            .and_then(|i| i.parse::<u32>().ok())
            .filter(|i| *i > 0)
            .unwrap_or(1);
        refs.push(SessionRef {
            id: id.clone(),
            step,
            iteration,
        });
    }
    refs.reverse();
    let current = flow.current.as_deref();
    refs.sort_by_key(|r| Some(r.step.as_str()) != current);
    refs
}

/// Session an activity card shows for a run: the running stage's last session, else the last stage that has one.
pub fn run_session(run: &IssueRun) -> Option<&str> {
    let stages = run.stages.as_deref()?;
    let last = |s: &&crate::api::types::RunStage| !s.session_ids.is_empty();
    stages
        .iter()
        .rfind(|s| s.status == "running" && last(s))
        .or_else(|| stages.iter().rfind(last))
        .and_then(|s| s.session_ids.last().map(String::as_str))
}

/// Step that started each run (`review:0:start_pipeline` gives `review`), first start wins.
pub fn step_of_runs(flow: &IssueFlow) -> HashMap<&str, &str> {
    let mut out = HashMap::new();
    for (effect, id) in &flow.sessions.0 {
        out.entry(id.as_str())
            .or_insert_with(|| effect.split(':').next().unwrap_or(effect));
    }
    out
}

/// A step needing a human: failed, escalated or waiting for a decision.
pub fn has_blocked_step(flow: &IssueFlow) -> bool {
    flow.steps
        .values()
        .any(|s| matches!(s.status.as_str(), "failed" | "escalated" | "waiting_human"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flow(json: serde_json::Value) -> IssueFlow {
        serde_json::from_value(json).unwrap()
    }

    fn base() -> IssueFlow {
        flow(serde_json::json!({
            "key": "GH-7",
            "def": {"id": "dev", "version": 1, "steps": [
                {"id": "plan", "phase": "plan"},
                {"id": "loop", "phase": "build", "kind": "loop", "body": [
                    {"id": "code", "phase": "build"}, {"id": "check", "phase": "build"}]},
                {"id": "ok", "phase": "merge", "kind": "human"}]},
            "status": "failed",
            "current": "check",
            "steps": {
                "plan": {"status": "done"},
                "loop": {"status": "running", "iteration": 2},
                "code": {"status": "done"},
                "check": {"status": "failed", "detail": "boom"}}
        }))
    }

    #[test]
    fn run_session_prefers_running_stage() {
        let run: IssueRun = serde_json::from_value(serde_json::json!({"stages":[
            {"name":"a","status":"running","sessionIds":["s1","s2"]},
            {"name":"b","status":"pending","sessionIds":[]},
            {"name":"c","status":"done","sessionIds":["s3"]}]}))
        .unwrap();
        assert_eq!(run_session(&run), Some("s2"));
        let done: IssueRun = serde_json::from_value(serde_json::json!({"stages":[
            {"name":"a","status":"done","sessionIds":["s1"]},
            {"name":"b","status":"skipped","sessionIds":[]}]}))
        .unwrap();
        assert_eq!(run_session(&done), Some("s1"));
        assert_eq!(run_session(&IssueRun::default()), None);
    }

    #[test]
    fn one_job_per_phase_with_loop_members_flagged() {
        let f = base();
        let jobs = build_jobs(&f);
        let view: Vec<_> = jobs.iter().map(|j| (j.id.as_str(), j.status)).collect();
        assert_eq!(
            view,
            vec![
                ("plan", IconStatus::Success),
                ("build", IconStatus::Failure),
                ("merge", IconStatus::Pending)
            ]
        );
        let build: Vec<_> = jobs[1]
            .steps
            .iter()
            .map(|s| (s.step.id, s.parent, s.children))
            .collect();
        assert_eq!(
            build,
            vec![
                ("loop", None, 2),
                ("code", Some("loop"), 0),
                ("check", Some("loop"), 0)
            ]
        );
        assert_eq!(jobs[1].finished, 1);
    }

    #[test]
    fn stopped_job_clock_ends_at_last_finished_step() {
        let f = flow(serde_json::json!({
            "def": {"id": "dev", "steps": [
                {"id": "a", "phase": "merge"}, {"id": "b", "phase": "merge"}, {"id": "c", "phase": "merge"}]},
            "steps": {
                "a": {"status": "done", "started_at": "2026-11-08T10:00:00Z", "finished_at": "2026-11-08T10:01:00Z"},
                "b": {"status": "failed", "started_at": "2026-11-08T10:01:00Z", "finished_at": "2026-11-08T10:02:00Z"}}
        }));
        let jobs = build_jobs(&f);
        assert_eq!(jobs[0].ended_at, Some("2026-11-08T10:02:00Z"));
        assert_eq!(jobs[0].started_at, Some("2026-11-08T10:00:00Z"));
    }

    #[test]
    fn step_without_phase_joins_previous_and_loop_its_members() {
        let f = flow(serde_json::json!({
            "def": {"id": "dev", "steps": [
                {"id": "setup", "phase": "prepare"},
                {"id": "loop", "kind": "loop", "body": [{"id": "test", "phase": "test"}]},
                {"id": "label"},
                {"id": "merge", "phase": "merge"}]}
        }));
        let jobs = build_jobs(&f);
        let view: Vec<_> = jobs
            .iter()
            .map(|j| {
                (
                    j.id.as_str(),
                    j.steps.iter().map(|s| s.step.id).collect::<Vec<_>>(),
                )
            })
            .collect();
        assert_eq!(
            view,
            vec![
                ("prepare", vec!["setup"]),
                ("test", vec!["loop", "test", "label"]),
                ("merge", vec!["merge"])
            ]
        );
    }

    #[test]
    fn default_job_and_human_step() {
        let f = base();
        let jobs = build_jobs(&f);
        assert_eq!(default_job(&jobs), Some("build"));
        assert_eq!(default_job(&[]), None);
        let human: Vec<_> = jobs
            .iter()
            .flat_map(|j| j.steps.iter())
            .filter(|s| is_human_step(&s.step))
            .map(|s| s.step.id)
            .collect();
        assert_eq!(human, vec!["ok"]);
    }

    #[test]
    fn sessions_keep_order_and_current_step_first() {
        let f: IssueFlow = serde_json::from_str(
            r#"{"current": "review", "sessions": {
                "plan:1:start_pipeline": "run-a",
                "review:2:start_pipeline": "run-b",
                "fix:1:start_pipeline": "run-c",
                "again:1:start_pipeline": "run-c"}}"#,
        )
        .unwrap();
        let refs = session_refs(&f);
        let ids: Vec<_> = refs.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids, vec!["run-b", "run-c", "run-a"]);
        assert_eq!(refs[0].iteration, 2);
        assert_eq!(run_ids_of(&f), vec!["run-a", "run-b", "run-c"]);
        assert_eq!(session_of_step(&f, "review"), Some("run-b"));
        assert_eq!(runs_of_step(&f, "fix"), vec!["run-c"]);
        assert_eq!(step_of_runs(&f)["run-c"], "fix");
    }

    #[test]
    fn blocked_step_detection_and_labels() {
        assert!(has_blocked_step(&base()));
        assert!(!has_blocked_step(&flow(
            serde_json::json!({"steps": {"a": {"status": "done"}}})
        )));
        assert_eq!(flow_label("aborted"), "abandonné");
        assert_eq!(flow_pill("waiting_human").unwrap().0, "décision attendue");
        assert_eq!(step_icon("waiting_external"), IconStatus::Running);
    }
}
