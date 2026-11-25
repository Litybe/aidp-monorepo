//! Unblock logic (port of `unblockState.ts`) and the daemon refusals of step actions in French.
use super::ticket::{column_of, Column};
use crate::api::client::ApiError;
use crate::api::types::issue::IssueFlow;
use crate::api::types::Ticket;
use crate::format::parse_rfc3339;
use serde_json::{json, Value};

/// What the unblock actions need to know about a flow.
#[derive(Debug, Clone, PartialEq)]
pub struct FlowFacts {
    pub key: String,
    pub status: String,
    /// The step the flow is on.
    pub step_id: Option<String>,
    /// When that step started, if known (stuck detection).
    pub step_started_at: Option<String>,
}

pub fn facts_of(flow: &IssueFlow) -> FlowFacts {
    FlowFacts {
        key: flow.key.clone(),
        status: flow.status.clone(),
        step_id: flow.current.clone(),
        step_started_at: flow
            .current
            .as_ref()
            .and_then(|c| flow.steps.get(c))
            .and_then(|s| s.started_at.clone()),
    }
}

/// A running step older than this, with no news, is taken for stuck.
pub const STUCK_AFTER_MS: f64 = 30.0 * 60_000.0;

/// A step in one of these states can be retried or skipped by hand.
pub fn is_step_unblockable(flow_status: &str, step_status: Option<&str>) -> bool {
    !matches!(flow_status, "done" | "aborted")
        && matches!(
            step_status,
            Some("failed" | "escalated" | "waiting_external" | "running")
        )
}

pub fn is_flow_stuck(flow: &FlowFacts, now_ms: f64) -> bool {
    if !matches!(flow.status.as_str(), "running" | "waiting_external") {
        return false;
    }
    flow.step_started_at
        .as_deref()
        .and_then(parse_rfc3339)
        .is_some_and(|s| now_ms - s > STUCK_AFTER_MS)
}

/// Ms until a running step turns « stuck » (one-shot repaint), `None` when it cannot.
pub fn stuck_in_ms(flow: &FlowFacts, now_ms: f64) -> Option<f64> {
    if !matches!(flow.status.as_str(), "running" | "waiting_external") {
        return None;
    }
    let left = STUCK_AFTER_MS - (now_ms - parse_rfc3339(flow.step_started_at.as_deref()?)?);
    (left > 0.0).then_some(left + 50.0)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Recovery {
    /// Show the « Débloquer » block.
    pub needed: bool,
    pub abort: bool,
    /// Put the ticket back in test / dev by hand.
    pub reset_ticket: bool,
    /// Abort the flow then put the ticket back in test.
    pub abort_and_test: bool,
}

pub fn can_abort(flow_status: &str) -> bool {
    matches!(
        flow_status,
        "running"
            | "pausing"
            | "paused"
            | "waiting_human"
            | "waiting_external"
            | "failed"
            | "escalated"
    )
}

/// Only the actions that make sense for the current state of the ticket and its flow.
pub fn recovery_of(ticket: &Ticket, flow: Option<&FlowFacts>, stuck: bool) -> Recovery {
    let blocked = column_of(ticket) == Some(Column::Blocked);
    let dead =
        flow.is_some_and(|f| matches!(f.status.as_str(), "failed" | "escalated" | "aborted"));
    let pausing = flow.is_some_and(|f| f.status == "pausing");
    let needed = blocked || dead || pausing || stuck;
    let abortable = flow.is_some_and(|f| can_abort(&f.status));
    Recovery {
        needed,
        abort: needed && abortable,
        reset_ticket: needed,
        abort_and_test: needed && abortable,
    }
}

pub fn to_test_body() -> Value {
    json!({"status": "in-progress", "phase": "to-test", "reason": "remis en test depuis le studio", "force": true})
}

pub fn to_dev_body() -> Value {
    json!({"status": "todo", "phase": "dev", "reason": "remis en dev depuis le studio", "force": true})
}

/// A refusal of retry / skip in French; the daemon's 409 codes are mapped, anything else keeps the daemon message.
pub fn step_error_message(e: &ApiError) -> String {
    if let ApiError::Http {
        status: 409,
        code: Some(code),
        message,
        ..
    } = e
    {
        match code.as_str() {
            "step_not_current" => return "Cette étape n'est pas celle sur laquelle le flow est.".into(),
            "step_not_actionable" => {
                return "Cette étape n'a pas encore démarré ou est déjà terminée : rien à relancer ni à passer."
                    .into()
            }
            "human_gate_skip_refused" => {
                return "Passer cette validation est refusé : un merge ou un déploiement en dépend, l'approbation humaine est requise."
                    .into()
            }
            _ => return format!("{message} ({code})"),
        }
    }
    e.to_string()
}

/// One entry of a context field as text: a string, or an object's title / description / message / reason.
fn texts_of(v: &Value) -> Vec<String> {
    match v {
        Value::Null => vec![],
        Value::String(s) => Some(s.trim().to_string())
            .filter(|s| !s.is_empty())
            .into_iter()
            .collect(),
        Value::Array(a) => a.iter().flat_map(texts_of).collect(),
        Value::Object(o) => ["title", "description", "message", "reason"]
            .iter()
            .find_map(|k| {
                o.get(*k)
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty())
            })
            .map_or_else(|| vec![v.to_string()], |s| vec![s.trim().to_string()]),
        other => vec![other.to_string()],
    }
}

/// « Escalade » line: `decision : reason (stage)`; falls back to the generic text.
fn escalation_text(v: &Value) -> Vec<String> {
    if let Some(a) = v.as_array() {
        return a.iter().flat_map(escalation_text).collect();
    }
    let Some(o) = v.as_object() else {
        return texts_of(v);
    };
    let get = |k: &str| {
        o.get(k)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
    };
    let mut s = match (get("decision"), get("reason")) {
        (Some(d), Some(r)) => format!("{d} : {r}"),
        (Some(x), None) | (None, Some(x)) => x.to_string(),
        (None, None) => return texts_of(v),
    };
    if let Some(st) = get("stage") {
        s.push_str(&format!(" ({st})"));
    }
    vec![s]
}

/// The labelled lines explaining why a step asks a human (inbox `context`, or a step's outputs).
pub fn context_lines(ctx: &Value) -> Vec<(&'static str, String)> {
    let mut out = Vec::new();
    let mut add = |label: &'static str, key: &str, f: fn(&Value) -> Vec<String>| {
        if let Some(v) = ctx.get(key) {
            out.extend(f(v).into_iter().map(|t| (label, t)));
        }
    };
    add("Raison", "verdict", texts_of);
    add("À corriger", "spec_issues", texts_of);
    add("Blocage", "blocked_reason", texts_of);
    add("Escalade", "escalations", escalation_text);
    add("Constats", "findings", texts_of);
    add("Résumé", "summary", texts_of);
    add("Suivi", "follow_ups", texts_of);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ticket(status: &str) -> Ticket {
        Ticket {
            key: "GH-227".into(),
            status: status.into(),
            ..Default::default()
        }
    }

    fn facts(status: &str) -> FlowFacts {
        FlowFacts {
            key: "GH-227".into(),
            status: status.into(),
            step_id: Some("s".into()),
            step_started_at: Some("2026-11-06T10:00:00Z".into()),
        }
    }

    #[test]
    fn step_actions_limited_to_live_flows_and_actionable_steps() {
        for s in ["failed", "escalated", "waiting_external", "running"] {
            assert!(is_step_unblockable("failed", Some(s)));
        }
        for s in ["pending", "done", "skipped", "waiting_human"] {
            assert!(!is_step_unblockable("running", Some(s)));
        }
        assert!(!is_step_unblockable("done", Some("failed")));
        assert!(!is_step_unblockable("aborted", Some("running")));
        assert!(!is_step_unblockable("running", None));
    }

    #[test]
    fn stuck_after_thirty_minutes() {
        let f = facts("running");
        let start = parse_rfc3339("2026-11-06T10:00:00Z").unwrap();
        assert!(!is_flow_stuck(&f, start + STUCK_AFTER_MS - 1.0));
        assert!(is_flow_stuck(&f, start + STUCK_AFTER_MS + 1.0));
        assert!(!is_flow_stuck(
            &facts("paused"),
            start + STUCK_AFTER_MS * 5.0
        ));
        assert_eq!(stuck_in_ms(&f, start + STUCK_AFTER_MS + 1.0), None);
        assert!(stuck_in_ms(&f, start).is_some());
    }

    #[test]
    fn nothing_for_a_healthy_ticket_everything_for_a_dead_flow() {
        let mut healthy = ticket("in-progress");
        healthy.flow_summary = Some(Default::default());
        assert!(!recovery_of(&healthy, Some(&facts("running")), false).needed);
        let dead = recovery_of(&ticket("in-progress"), Some(&facts("escalated")), false);
        assert_eq!(
            dead,
            Recovery {
                needed: true,
                abort: true,
                reset_ticket: true,
                abort_and_test: true
            }
        );
        let no_flow = recovery_of(&ticket("blocked"), None, false);
        assert_eq!(
            no_flow,
            Recovery {
                needed: true,
                abort: false,
                reset_ticket: true,
                abort_and_test: false
            }
        );
        assert!(recovery_of(&ticket("in-progress"), Some(&facts("pausing")), false).needed);
        assert!(recovery_of(&ticket("in-progress"), Some(&facts("running")), true).needed);
    }

    #[test]
    fn bodies_force_the_status() {
        assert_eq!(to_test_body()["phase"], "to-test");
        assert_eq!(to_dev_body()["status"], "todo");
        assert_eq!(to_dev_body()["force"], true);
    }

    #[test]
    fn daemon_409_codes_in_french() {
        let http = |code: &str| ApiError::Http {
            status: 409,
            code: Some(code.into()),
            message: "raw".into(),
            errors: vec![],
        };
        assert!(step_error_message(&http("step_not_current")).contains("pas celle"));
        assert!(step_error_message(&http("step_not_actionable")).contains("déjà terminée"));
        assert!(
            step_error_message(&http("human_gate_skip_refused")).contains("approbation humaine")
        );
        assert_eq!(
            step_error_message(&http("step_running")),
            "raw (step_running)"
        );
        assert_eq!(
            step_error_message(&ApiError::Unreachable),
            "daemon injoignable"
        );
    }

    #[test]
    fn context_lines_handle_every_shape() {
        let c = json!({
            "verdict": "changes_requested",
            "spec_issues": ["a", {"title": "b"}, {"x": 1}, ""],
            "blocked_reason": "ci rouge",
            "escalations": [{"id": "e1", "decision": "ask", "reason": "flou", "stage": "spec"}],
            "summary": {"message": "ok"},
            "follow_ups": "plus tard"
        });
        let l = context_lines(&c);
        let labels: Vec<_> = l.iter().map(|x| x.0).collect();
        assert_eq!(
            labels,
            [
                "Raison",
                "À corriger",
                "À corriger",
                "À corriger",
                "Blocage",
                "Escalade",
                "Résumé",
                "Suivi"
            ]
        );
        assert_eq!(l[3].1, r#"{"x":1}"#);
        assert_eq!(l[5].1, "ask : flou (spec)");
        assert_eq!(l[6].1, "ok");
        assert_eq!(
            context_lines(&json!({"spec_issues": "seul"})),
            [("À corriger", "seul".to_string())]
        );
        assert!(context_lines(&json!(null)).is_empty());
        assert!(context_lines(&json!({"spec_issues": null, "other": 1})).is_empty());
    }
}
