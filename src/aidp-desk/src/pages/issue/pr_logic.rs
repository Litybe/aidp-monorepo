//! Pure rules of the PR tab: thread order, check summary, enabled actions, merge gating, fix payload, attention.
use super::merge_ui::pending_merge_step;
use crate::api::types::issue::IssueFlow;
use crate::api::types::pr::{
    AttentionItem, CheckRun, PrComment, PrPoint, PrStatus, PrThread, SquadPr,
};
use crate::api::types::BusEvent;
use crate::ui::Tone;
use serde_json::{json, Value};
use std::collections::HashSet;

/// Unresolved threads first (current before outdated), then by file and line; resolved ones last.
pub fn ordered_threads(threads: &[PrThread]) -> Vec<usize> {
    let mut idx: Vec<usize> = (0..threads.len()).collect();
    idx.sort_by_key(|&i| {
        let t = &threads[i];
        (
            t.is_resolved,
            t.is_outdated,
            t.path.clone().unwrap_or_default(),
            t.line.unwrap_or(0),
        )
    });
    idx
}

pub fn unresolved_count(threads: &[PrThread]) -> usize {
    threads.iter().filter(|t| !t.is_resolved).count()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckKind {
    Pass,
    Fail,
    Pending,
    Neutral,
}

pub fn check_kind(r: &CheckRun) -> CheckKind {
    if !r.status.eq_ignore_ascii_case("COMPLETED") {
        return CheckKind::Pending;
    }
    match r
        .conclusion
        .as_deref()
        .map(str::to_ascii_uppercase)
        .as_deref()
    {
        Some("SUCCESS") => CheckKind::Pass,
        Some("FAILURE" | "TIMED_OUT" | "CANCELLED" | "ACTION_REQUIRED" | "STARTUP_FAILURE") => {
            CheckKind::Fail
        }
        _ => CheckKind::Neutral,
    }
}

/// « 2 réussis · 1 échoué · 1 en cours » with the tone of the daemon verdict.
pub fn check_summary(runs: &[CheckRun], verdict: &str) -> (String, Tone) {
    if runs.is_empty() {
        return ("Aucun check".into(), Tone::Muted);
    }
    let n = |k| runs.iter().filter(|r| check_kind(r) == k).count();
    let (p, f, w) = (
        n(CheckKind::Pass),
        n(CheckKind::Fail),
        n(CheckKind::Pending),
    );
    let tone = match verdict {
        "failed" => Tone::Danger,
        "pending" => Tone::Warn,
        "passed" => Tone::Ok,
        _ if f > 0 => Tone::Danger,
        _ if w > 0 => Tone::Warn,
        _ => Tone::Muted,
    };
    (
        format!(
            "{p} réussi{} · {f} échoué{} · {w} en cours",
            if p > 1 { "s" } else { "" },
            if f > 1 { "s" } else { "" }
        ),
        tone,
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PrActions {
    pub ready: bool,
    pub update_branch: bool,
    pub comment: bool,
    pub fix: bool,
}

/// Which write actions the PR state allows (the daemon still answers 403 / 409 on its own rules).
pub fn actions_for(st: &PrStatus) -> PrActions {
    let open = st.state == "open";
    PrActions {
        ready: open && st.is_draft,
        update_branch: open && st.behind_by.unwrap_or(0) > 0,
        comment: open,
        fix: open && !st.viewer.is_empty() && st.viewer == st.author,
    }
}

pub fn state_label(st: &PrStatus) -> (&'static str, Tone) {
    match st.state.as_str() {
        "merged" => ("Mergée", Tone::Human),
        "closed" => ("Fermée", Tone::Danger),
        _ if st.is_draft => ("Brouillon", Tone::Muted),
        "open" => ("Ouverte", Tone::Ok),
        _ => ("État inconnu", Tone::Muted),
    }
}

pub fn decision_label(decision: &str) -> (&'static str, Tone) {
    match decision {
        "approved" => ("Approuvée", Tone::Ok),
        "changes_requested" => ("Changements demandés", Tone::Danger),
        "review_required" => ("Revue requise", Tone::Warn),
        _ => ("Sans décision", Tone::Muted),
    }
}

pub fn gate_label(id: &str) -> &'static str {
    match id {
        "open" => "La PR n'est plus ouverte",
        "not_draft" => "La PR est encore en brouillon",
        "no_changes_requested" => "Des changements sont demandés",
        "approved" => "Approbation manquante",
        "checks" => "Les checks ne sont pas verts",
        "no_conflict" => "La PR a des conflits",
        "threads" => "Des conversations restent à résoudre",
        _ => "Condition de merge non remplie",
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MergeRoute {
    /// The ticket flow waits on this human step: the button approves the step, never `prs/merge`.
    Flow(String),
    /// No pending merge step: `prs/merge` behind an explicit confirm.
    Direct,
    Blocked(String),
}

pub fn merge_route(flow: Option<&IssueFlow>, st: &PrStatus) -> MergeRoute {
    if st.state != "open" {
        return MergeRoute::Blocked("La PR n'est plus ouverte.".into());
    }
    if let Some(step) = flow.and_then(pending_merge_step) {
        return MergeRoute::Flow(step.to_string());
    }
    if st.is_draft {
        return MergeRoute::Blocked(
            "La PR est en brouillon : la passer « prête pour revue ».".into(),
        );
    }
    if !st.gate.ok {
        let why = st
            .gate
            .items
            .iter()
            .find(|i| !i.ok)
            .map_or("condition inconnue", |i| gate_label(&i.id));
        return MergeRoute::Blocked(format!("Merge refusé par la porte de la PR : {why}."));
    }
    MergeRoute::Direct
}

pub fn comment_body(points: &[PrPoint]) -> String {
    points
        .iter()
        .map(|p| p.body.as_str())
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn is_mine(comment: &PrComment, viewer: &str) -> bool {
    !viewer.is_empty() && comment.author == viewer
}

/// Body of `POST /api/prs/fix`.
pub fn fix_body(
    repo: &str,
    number: u64,
    threads: &[String],
    points: &[String],
    note: &str,
) -> Value {
    let mut b = json!({"repo": repo, "number": number, "threads": threads, "points": points});
    if !note.trim().is_empty() {
        b["note"] = json!(note.trim());
    }
    b
}

/// The `note` of a fix session started from a failing check.
pub fn check_note(run: &CheckRun, extra: &str) -> String {
    let mut s = format!(
        "Le check « {} » est en échec (conclusion {}).",
        run.name,
        run.conclusion.as_deref().unwrap_or("inconnue")
    );
    if let Some(u) = run.url.as_deref().filter(|u| !u.is_empty()) {
        s.push_str(&format!(" Détails : {u}"));
    }
    if !extra.trim().is_empty() {
        s.push_str(&format!("\n{}", extra.trim()));
    }
    s
}

pub fn pr_fingerprints<'a>(items: &'a [AttentionItem], repo: &str, number: u64) -> Vec<&'a str> {
    items
        .iter()
        .filter(|i| i.repo == repo && i.number == number)
        .map(|i| i.fingerprint.as_str())
        .collect()
}

/// Ticket keys whose tracked PR has an unread attention signal.
pub fn attention_ticket_keys(items: &[AttentionItem], prs: &[SquadPr]) -> HashSet<String> {
    prs.iter()
        .filter(|p| {
            items
                .iter()
                .any(|i| i.repo == p.repo && i.number == p.number)
        })
        .filter_map(|p| p.flow.as_ref().map(|f| f.key.clone()))
        .filter(|k| !k.is_empty())
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixSession {
    pub session_id: String,
    pub ended: bool,
    pub reply_check: String,
    pub error: Option<String>,
}

/// The latest `pr.fix_session` event of this PR.
pub fn latest_fix<'a>(
    events: impl DoubleEndedIterator<Item = &'a BusEvent>,
    repo: &str,
    number: u64,
) -> Option<FixSession> {
    let e = events.rev().find(|e| {
        e.kind == "pr.fix_session"
            && e.data.get("repo").and_then(Value::as_str) == Some(repo)
            && e.data.get("number").and_then(Value::as_u64) == Some(number)
    })?;
    let s = |k: &str| e.data.get(k).and_then(Value::as_str).map(str::to_string);
    Some(FixSession {
        session_id: s("sessionId")?,
        ended: s("phase").as_deref() == Some("ended"),
        reply_check: s("replyCheck").unwrap_or_default(),
        error: s("error"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::types::pr::GateItem;

    fn thread(path: &str, line: u64, resolved: bool, outdated: bool) -> PrThread {
        PrThread {
            thread_id: format!("{path}:{line}"),
            path: Some(path.into()),
            line: Some(line),
            is_resolved: resolved,
            is_outdated: outdated,
            comments: vec![],
        }
    }

    fn run(status: &str, concl: Option<&str>) -> CheckRun {
        CheckRun {
            name: "build".into(),
            status: status.into(),
            conclusion: concl.map(Into::into),
            url: Some("https://ci/1".into()),
        }
    }

    fn open_pr() -> PrStatus {
        PrStatus {
            state: "open".into(),
            viewer: "me".into(),
            author: "me".into(),
            gate: crate::api::types::pr::PrGate {
                ok: true,
                ..Default::default()
            },
            ..Default::default()
        }
    }

    fn pending_flow() -> IssueFlow {
        serde_json::from_str(
            r#"{"current":"merge_approval","steps":{"merge_approval":{"status":"waiting_human"}}}"#,
        )
        .unwrap()
    }

    #[test]
    fn unresolved_threads_first_then_file_and_line() {
        let ts = vec![
            thread("b.rs", 1, true, false),
            thread("b.rs", 9, false, true),
            thread("b.rs", 2, false, false),
            thread("a.rs", 30, false, false),
            thread("a.rs", 5, false, false),
        ];
        let order: Vec<_> = ordered_threads(&ts)
            .iter()
            .map(|&i| ts[i].thread_id.clone())
            .collect();
        assert_eq!(order, ["a.rs:5", "a.rs:30", "b.rs:2", "b.rs:9", "b.rs:1"]);
        assert_eq!(unresolved_count(&ts), 4);
    }

    #[test]
    fn check_kinds_and_summary() {
        assert_eq!(check_kind(&run("IN_PROGRESS", None)), CheckKind::Pending);
        assert_eq!(
            check_kind(&run("COMPLETED", Some("SUCCESS"))),
            CheckKind::Pass
        );
        assert_eq!(
            check_kind(&run("COMPLETED", Some("TIMED_OUT"))),
            CheckKind::Fail
        );
        assert_eq!(
            check_kind(&run("COMPLETED", Some("SKIPPED"))),
            CheckKind::Neutral
        );
        let runs = vec![
            run("COMPLETED", Some("SUCCESS")),
            run("COMPLETED", Some("SUCCESS")),
            run("COMPLETED", Some("FAILURE")),
            run("QUEUED", None),
        ];
        let (s, tone) = check_summary(&runs, "pending");
        assert_eq!(s, "2 réussis · 1 échoué · 1 en cours");
        assert_eq!(tone, Tone::Warn);
        assert_eq!(check_summary(&runs, "failed").1, Tone::Danger);
        assert_eq!(check_summary(&[], "none").0, "Aucun check");
    }

    #[test]
    fn actions_follow_the_pr_state() {
        let mut p = open_pr();
        assert_eq!(
            actions_for(&p),
            PrActions {
                ready: false,
                update_branch: false,
                comment: true,
                fix: true
            }
        );
        p.is_draft = true;
        p.behind_by = Some(3);
        let a = actions_for(&p);
        assert!(a.ready && a.update_branch);
        p.author = "other".into();
        assert!(!actions_for(&p).fix);
        p.state = "merged".into();
        assert_eq!(
            actions_for(&p),
            PrActions {
                ready: false,
                update_branch: false,
                comment: false,
                fix: false
            }
        );
    }

    #[test]
    fn merge_goes_through_the_pending_flow_step() {
        let flow = pending_flow();
        let mut p = open_pr();
        assert_eq!(
            merge_route(Some(&flow), &p),
            MergeRoute::Flow("merge_approval".into())
        );
        p.gate.ok = false;
        assert_eq!(
            merge_route(Some(&flow), &p),
            MergeRoute::Flow("merge_approval".into())
        );
        assert!(matches!(merge_route(None, &p), MergeRoute::Blocked(_)));
        let mut other = pending_flow();
        other.current = Some("human_merge".into());
        let st = other.steps.remove("merge_approval").unwrap();
        other.steps.insert("human_merge".into(), st);
        assert_eq!(
            merge_route(Some(&other), &p),
            MergeRoute::Flow("human_merge".into())
        );
    }

    #[test]
    fn direct_merge_only_when_open_ready_and_gate_green() {
        let mut p = open_pr();
        assert_eq!(merge_route(None, &p), MergeRoute::Direct);
        p.is_draft = true;
        assert!(matches!(merge_route(None, &p), MergeRoute::Blocked(_)));
        p.is_draft = false;
        p.gate.ok = false;
        p.gate.items = vec![GateItem {
            id: "checks".into(),
            ok: false,
            reason: None,
        }];
        match merge_route(None, &p) {
            MergeRoute::Blocked(m) => assert!(m.contains("checks")),
            o => panic!("{o:?}"),
        }
        p.state = "merged".into();
        assert!(matches!(
            merge_route(Some(&pending_flow()), &p),
            MergeRoute::Blocked(_)
        ));
    }

    #[test]
    fn fix_payload_and_note() {
        let b = fix_body("o/r", 4, &["T1".into()], &["9#0".into()], "  ");
        assert_eq!(b["threads"][0], "T1");
        assert_eq!(b["points"][0], "9#0");
        assert!(b.get("note").is_none());
        assert_eq!(fix_body("o/r", 4, &[], &[], " vite ")["note"], "vite");
        let n = check_note(&run("COMPLETED", Some("FAILURE")), "regarde le log");
        assert!(
            n.contains("« build »") && n.contains("https://ci/1") && n.ends_with("regarde le log")
        );
    }

    #[test]
    fn attention_maps_to_prs_and_tickets() {
        let items = vec![
            AttentionItem {
                fingerprint: "a".into(),
                repo: "o/r".into(),
                number: 4,
                signal: "new_comment".into(),
            },
            AttentionItem {
                fingerprint: "b".into(),
                repo: "o/r".into(),
                number: 5,
                signal: "conflict".into(),
            },
        ];
        assert_eq!(pr_fingerprints(&items, "o/r", 4), ["a"]);
        let prs = vec![
            SquadPr {
                repo: "o/r".into(),
                number: 4,
                flow: Some(crate::api::types::pr::SquadFlow { key: "GH-1".into() }),
            },
            SquadPr {
                repo: "o/r".into(),
                number: 5,
                flow: None,
            },
            SquadPr {
                repo: "o/r".into(),
                number: 6,
                flow: Some(crate::api::types::pr::SquadFlow { key: "GH-2".into() }),
            },
        ];
        let keys = attention_ticket_keys(&items, &prs);
        assert_eq!(keys.len(), 1);
        assert!(keys.contains("GH-1"));
    }

    #[test]
    fn latest_fix_session_of_the_pr() {
        let ev = |phase: &str, n: u64| BusEvent {
            kind: "pr.fix_session".into(),
            data: json!({"repo":"o/r","number":n,"sessionId":"s1","phase":phase,"replyCheck":"all_answered"}),
            ..Default::default()
        };
        let evs = [ev("started", 4), ev("ended", 4), ev("started", 9)];
        let f = latest_fix(evs.iter(), "o/r", 4).unwrap();
        assert!(f.ended);
        assert_eq!(f.reply_check, "all_answered");
        assert!(latest_fix(evs.iter(), "o/r", 7).is_none());
    }
}
