//! How alive a session looks (port of `liveness.ts`): status + age of the last stream event.
use crate::format::parse_rfc3339;
use crate::session_status::{is_final, QUEUED, RUNNING, STARTING, WAITING_USER};
use crate::ui::Tone;

/// Last event younger than this: the agent is working.
pub const WORKING_MAX_MS: f64 = 60_000.0;
/// Younger than this (and older than `WORKING_MAX_MS`): silent. Older, still running: probably stuck.
pub const SILENT_MAX_MS: f64 = 5.0 * 60_000.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Liveness {
    Working,
    Silent,
    Stuck,
    Awaiting,
    Done,
    Failed,
    Queued,
    Unknown,
}

impl Liveness {
    pub fn label(self) -> &'static str {
        match self {
            Liveness::Working => "travaille",
            Liveness::Silent => "silencieux",
            Liveness::Stuck => "bloqué ?",
            Liveness::Awaiting => "attend une réponse",
            Liveness::Done => "terminé",
            Liveness::Failed => "échec",
            Liveness::Queued => "en file",
            Liveness::Unknown => "inconnu",
        }
    }
    pub fn tone(self) -> Tone {
        match self {
            Liveness::Working => Tone::Ok,
            Liveness::Silent | Liveness::Awaiting => Tone::Warn,
            Liveness::Stuck | Liveness::Failed => Tone::Danger,
            _ => Tone::Muted,
        }
    }
    /// States that ask for a human look.
    pub fn needs_attention(self) -> bool {
        matches!(
            self,
            Liveness::Stuck | Liveness::Awaiting | Liveness::Failed
        )
    }
}

pub struct LivenessInput<'a> {
    /// `SessionRecord.status`: queued, starting, running, waiting_user, cancelling, done, failed, cancelled, orphaned.
    pub status: Option<&'a str>,
    /// A question is pending, or the last event is an `AskUserQuestion`.
    pub awaiting_reply: bool,
    /// UNIX ms of the last stream event.
    pub last_event_at: Option<f64>,
    /// Session start: reference while no event arrived.
    pub started_at: Option<&'a str>,
    pub now: f64,
}

/// Reference instant for the age of a running session.
fn reference(i: &LivenessInput) -> Option<f64> {
    i.last_event_at
        .or_else(|| i.started_at.and_then(parse_rfc3339))
}

pub fn liveness_of(i: &LivenessInput) -> Liveness {
    match i.status {
        None => Liveness::Unknown,
        Some("done") => Liveness::Done,
        Some(QUEUED | STARTING) => Liveness::Queued,
        Some(WAITING_USER) => Liveness::Awaiting,
        Some(RUNNING) if i.awaiting_reply => Liveness::Awaiting,
        Some(RUNNING) => match reference(i) {
            None => Liveness::Unknown,
            Some(r) => {
                let age = i.now - r;
                if age < WORKING_MAX_MS {
                    Liveness::Working
                } else if age < SILENT_MAX_MS {
                    Liveness::Silent
                } else {
                    Liveness::Stuck
                }
            }
        },
        Some(s) if is_final(s) => Liveness::Failed,
        Some(_) => Liveness::Unknown,
    }
}

/// Milliseconds until `liveness_of` flips by itself (one-shot repaint), `None` when it cannot.
pub fn next_flip_ms(i: &LivenessInput) -> Option<f64> {
    if i.status != Some(RUNNING) || i.awaiting_reply {
        return None;
    }
    let age = i.now - reference(i)?;
    [WORKING_MAX_MS, SILENT_MAX_MS]
        .into_iter()
        .find(|t| age < *t)
        .map(|t| t - age + 50.0)
}

/// « il y a 12 s », « il y a 3 min », « il y a 2 h ».
pub fn ago_label(at: Option<f64>, now: f64) -> String {
    let Some(at) = at else {
        return "aucune".into();
    };
    let s = ((now - at) / 1000.0).round().max(0.0) as u64;
    match s {
        0..=59 => format!("il y a {s} s"),
        60..=3599 => format!("il y a {} min", s / 60),
        _ => format!("il y a {} h", s / 3600),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(status: Option<&str>, last: Option<f64>, now: f64) -> LivenessInput<'_> {
        LivenessInput {
            status,
            awaiting_reply: false,
            last_event_at: last,
            started_at: None,
            now,
        }
    }

    #[test]
    fn age_thresholds() {
        let now = 1_000_000.0;
        let at = |age: f64| liveness_of(&input(Some("running"), Some(now - age), now));
        assert_eq!(at(59_999.0), Liveness::Working);
        assert_eq!(at(60_000.0), Liveness::Silent);
        assert_eq!(at(299_999.0), Liveness::Silent);
        assert_eq!(at(300_000.0), Liveness::Stuck);
    }

    #[test]
    fn status_wins() {
        let now = 10.0;
        assert_eq!(liveness_of(&input(None, None, now)), Liveness::Unknown);
        assert_eq!(liveness_of(&input(Some("done"), None, now)), Liveness::Done);
        assert_eq!(
            liveness_of(&input(Some("queued"), None, now)),
            Liveness::Queued
        );
        assert_eq!(
            liveness_of(&input(Some("starting"), None, now)),
            Liveness::Queued
        );
        assert_eq!(
            liveness_of(&input(Some("waiting_user"), Some(now), now)),
            Liveness::Awaiting
        );
        for s in ["cancelling", "mystery"] {
            assert_eq!(
                liveness_of(&input(Some(s), None, now)),
                Liveness::Unknown,
                "{s}"
            );
        }
        assert_eq!(
            next_flip_ms(&input(Some("waiting_user"), Some(now), now)),
            None
        );
        for s in ["failed", "cancelled", "orphaned"] {
            assert_eq!(liveness_of(&input(Some(s), None, now)), Liveness::Failed);
        }
        let mut i = input(Some("running"), Some(now), now);
        i.awaiting_reply = true;
        assert_eq!(liveness_of(&i), Liveness::Awaiting);
        assert!(Liveness::Awaiting.needs_attention() && !Liveness::Working.needs_attention());
    }

    #[test]
    fn falls_back_on_start_time_then_unknown() {
        let start = parse_rfc3339("2026-11-06T10:00:00Z").unwrap();
        let mut i = input(Some("running"), None, start + 10_000.0);
        i.started_at = Some("2026-11-06T10:00:00Z");
        assert_eq!(liveness_of(&i), Liveness::Working);
        i.now = start + 400_000.0;
        assert_eq!(liveness_of(&i), Liveness::Stuck);
        assert_eq!(
            liveness_of(&input(Some("running"), None, 1.0)),
            Liveness::Unknown
        );
    }

    #[test]
    fn flip_schedule() {
        let now = 100_000.0;
        let i = input(Some("running"), Some(now - 10_000.0), now);
        assert_eq!(next_flip_ms(&i), Some(50_050.0));
        let i = input(Some("running"), Some(now - 400_000.0), now);
        assert_eq!(next_flip_ms(&i), None);
        assert_eq!(next_flip_ms(&input(Some("done"), None, now)), None);
    }

    #[test]
    fn ago() {
        assert_eq!(ago_label(None, 5.0), "aucune");
        assert_eq!(ago_label(Some(0.0), 12_000.0), "il y a 12 s");
        assert_eq!(ago_label(Some(0.0), 180_000.0), "il y a 3 min");
        assert_eq!(ago_label(Some(0.0), 7_300_000.0), "il y a 2 h");
        assert_eq!(ago_label(Some(10_000.0), 0.0), "il y a 0 s");
    }
}
