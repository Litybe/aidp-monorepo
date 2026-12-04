//! « Agents »: every active session of the daemon (and those ended in the last 30 min), the ones that need
//! the user first. Data: `GET /sessions` (invalidated by `session.*`) + one stream per running session.
use super::issue::liveness::{ago_label, liveness_of, next_flip_ms, Liveness, LivenessInput};
use super::issue::util::clip_chars;
use crate::api::keys;
use crate::api::types::{List, SessionRow, Ticket};
use crate::cx::Cx;
use crate::format::{elapsed, now_ms, parse_rfc3339};
use crate::realtime::LineKind;
use crate::session_actions;
use crate::session_status::{is_live, QUEUED};
use crate::theme;
use crate::ui::{self, Tone};
use egui::{RichText, Ui};
use std::collections::HashMap;
use std::time::Duration;

/// Ended sessions stay listed this long.
pub const ENDED_WINDOW_MS: f64 = 30.0 * 60_000.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    /// Waiting for the user, silent or probably stuck: shown expanded.
    Needs,
    /// Working normally (or queued): compact.
    Quiet,
    Ended,
}

pub fn group_of(live: Liveness) -> Group {
    match live {
        Liveness::Awaiting | Liveness::Stuck | Liveness::Silent => Group::Needs,
        Liveness::Working | Liveness::Queued => Group::Quiet,
        Liveness::Done | Liveness::Failed | Liveness::Unknown => Group::Ended,
    }
}

/// Waiting for you, then blocked, silent, working, queued, ended.
fn rank(l: Liveness) -> u8 {
    match l {
        Liveness::Awaiting => 0,
        Liveness::Stuck => 1,
        Liveness::Silent => 2,
        Liveness::Working => 3,
        Liveness::Queued => 4,
        _ => 5,
    }
}

/// Active (live / queued) or ended less than 30 min ago.
pub fn is_visible(r: &SessionRow, now: f64) -> bool {
    match r.status.as_str() {
        s if is_live(s) || s == QUEUED => true,
        _ => r
            .ended_at
            .as_deref()
            .and_then(parse_rfc3339)
            .is_some_and(|t| now - t <= ENDED_WINDOW_MS),
    }
}

pub struct Agent {
    pub row: SessionRow,
    pub live: Liveness,
    pub last_event_at: Option<f64>,
    pub last_line: Option<String>,
}

/// Rank order, newest first inside a rank.
pub fn sort_agents(v: &mut [Agent]) {
    v.sort_by(|a, b| {
        rank(a.live)
            .cmp(&rank(b.live))
            .then_with(|| b.row.started_at.cmp(&a.row.started_at))
    });
}

#[derive(Default)]
pub struct AgentsPage;

fn session_tone(l: Liveness) -> Tone {
    match l {
        Liveness::Done => Tone::Ok,
        t => t.tone(),
    }
}

impl AgentsPage {
    pub fn ui(&mut self, ui: &mut Ui, cx: &mut Cx) {
        ui::page_title(ui, "Agents");
        let q = cx.get::<List<SessionRow>>(keys::SESSIONS_LIST, "/sessions?limit=200");
        let titles: HashMap<String, String> = cx
            .get::<List<Ticket>>(keys::TICKET_LIST, "/tickets")
            .data
            .map(|l| {
                l.0.iter()
                    .map(|t| (t.key.clone(), t.summary.clone()))
                    .collect()
            })
            .unwrap_or_default();
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui::query_ui(ui, &q, |ui, rows| {
                    let now = now_ms();
                    let mut agents: Vec<Agent> = rows
                        .0
                        .iter()
                        .filter(|r| is_visible(r, now))
                        .map(|r| agent_of(cx, r, now))
                        .collect();
                    sort_agents(&mut agents);
                    if agents.is_empty() {
                        ui::muted(ui, "Aucune session active ni terminée depuis 30 min.");
                        return;
                    }
                    for (group, title) in [
                        (Group::Needs, "À traiter"),
                        (Group::Quiet, "En cours"),
                        (Group::Ended, "Terminées (30 min)"),
                    ] {
                        let list: Vec<&Agent> = agents
                            .iter()
                            .filter(|a| group_of(a.live) == group)
                            .collect();
                        if list.is_empty() {
                            continue;
                        }
                        ui.horizontal(|ui| {
                            ui::section_title(ui, title);
                            ui::count_pill(ui, list.len());
                        });
                        for a in list {
                            agent_card(ui, cx, a, &titles, now, group == Group::Needs);
                        }
                        ui.add_space(theme::GAP);
                    }
                });
            });
    }
}

fn agent_of(cx: &mut Cx, r: &SessionRow, now: f64) -> Agent {
    let live = is_live(&r.status);
    let (mut last_event_at, mut last_line, mut asking) = (None, None, false);
    if live {
        let s = cx.session_stream(&r.id);
        last_event_at = s.last_event_at();
        asking = s.last_kind() == Some(LineKind::Question);
        last_line = s.last_line().map(|l| l.text);
    }
    let input = LivenessInput {
        status: Some(r.status.as_str()),
        awaiting_reply: r.pending_question.is_some() || (live && asking),
        last_event_at,
        started_at: r.started_at.as_deref(),
        now,
    };
    if let Some(ms) = next_flip_ms(&input) {
        cx.ctx
            .request_repaint_after(Duration::from_millis(ms as u64));
    }
    Agent {
        live: liveness_of(&input),
        row: r.clone(),
        last_event_at,
        last_line,
    }
}

fn resume_button(ui: &mut Ui, cx: &mut Cx, r: &SessionRow, key: Option<&str>) {
    if let (false, Some(cid)) = (is_live(&r.status), r.resume_id()) {
        let cwd = r.cwd.as_deref().unwrap_or("");
        let cwd = cwd.strip_prefix("\\\\?\\").unwrap_or(cwd);
        if ui::ghost_button(ui, "Reprendre en session").clicked() {
            cx.open_session_beside(crate::nav::SessionRequest::Resume {
                cwd: cwd.into(),
                provider: r.provider.clone().unwrap_or_default(),
                id: cid.into(),
                title: key.unwrap_or("session").into(),
            });
        }
    }
}

/// One line for a session that needs nothing from you.
fn compact_row(ui: &mut Ui, cx: &mut Cx, a: &Agent, key: Option<&str>, title: &str, now: f64) {
    let t = theme::get();
    let r = &a.row;
    ui::card(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            ui::dot(ui, session_tone(a.live));
            if let Some(k) = key {
                if ui.link(RichText::new(k).monospace().strong()).clicked() {
                    cx.open_issue(k);
                }
            }
            ui.add(egui::Label::new(clip_chars(title, 60)).truncate())
                .on_hover_text(title);
            let stage = r.origin.as_ref().and_then(|o| o.label.as_deref());
            let info = format!(
                "{} · {} · {}",
                stage.or(r.template_id.as_deref()).unwrap_or("-"),
                r.model.as_deref().unwrap_or("modèle par défaut"),
                elapsed(r.started_at.as_deref(), r.ended_at.as_deref(), now)
            );
            ui.label(RichText::new(info).small().color(t.ink_muted));
            ui::pill(ui, a.live.label(), session_tone(a.live));
            meters(ui, r);
            resume_button(ui, cx, r, key);
            session_actions::buttons(ui, cx, &r.id, &r.status);
        });
    });
}

/// Context gauge and `3/7 · item` of one session; nothing when the daemon sends neither.
fn meters(ui: &mut Ui, r: &SessionRow) {
    if let Some(c) = &r.context {
        ui::session_meter::context_gauge(ui, c);
    }
    if let Some(s) = ui::session_meter::task_summary(&r.tasks) {
        ui.label(
            RichText::new(clip_chars(&s, 80))
                .small()
                .color(theme::get().ink_muted),
        );
    }
}

fn agent_card(
    ui: &mut Ui,
    cx: &mut Cx,
    a: &Agent,
    titles: &HashMap<String, String>,
    now: f64,
    expanded: bool,
) {
    let t = theme::get();
    let r = &a.row;
    let key = r.target.as_deref().filter(|k| !k.is_empty());
    let title = key
        .and_then(|k| titles.get(k).map(String::as_str))
        .or(r.title.as_deref())
        .unwrap_or("session");
    if !expanded {
        return compact_row(ui, cx, a, key, title, now);
    }
    ui::card(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            ui::dot(ui, session_tone(a.live));
            if let Some(k) = key {
                if ui.link(RichText::new(k).monospace().strong()).clicked() {
                    cx.open_issue(k);
                }
            }
            ui.add(egui::Label::new(RichText::new(clip_chars(title, 90)).strong()).truncate())
                .on_hover_text(title);
            ui::pill(ui, a.live.label(), session_tone(a.live));
        });
        ui.horizontal_wrapped(|ui| {
            let small =
                |ui: &mut Ui, s: String| ui.label(RichText::new(s).small().color(t.ink_muted));
            let stage = r.origin.as_ref().and_then(|o| o.label.as_deref());
            let tpl = r.template_id.as_deref();
            small(
                ui,
                [stage, tpl]
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>()
                    .join(" · "),
            );
            small(
                ui,
                r.model
                    .clone()
                    .unwrap_or_else(|| "modèle par défaut".into()),
            );
            small(
                ui,
                format!(
                    "durée {}",
                    elapsed(r.started_at.as_deref(), r.ended_at.as_deref(), now)
                ),
            );
            if is_live(&r.status) {
                small(
                    ui,
                    format!("activité : {}", ago_label(a.last_event_at, now)),
                );
            }
        });
        ui.horizontal_wrapped(|ui| meters(ui, r));
        if expanded {
            if let Some(q) = r
                .pending_question
                .as_ref()
                .and_then(|p| p.questions.first())
            {
                ui.label(
                    RichText::new(format!("? {}", clip_chars(&q.question, 240))).color(t.running),
                );
            }
            let line = a.last_line.as_deref().or(r.last_text.as_deref());
            if let Some(l) = line {
                let one = l.split_whitespace().collect::<Vec<_>>().join(" ");
                ui.add(
                    egui::Label::new(
                        RichText::new(clip_chars(&one, 220))
                            .monospace()
                            .small()
                            .color(t.ink_muted),
                    )
                    .truncate(),
                );
            }
        }
        ui.horizontal_wrapped(|ui| {
            if let Some(k) = key {
                if ui::ghost_button(ui, "Ouvrir le ticket").clicked() {
                    cx.open_issue(k);
                }
            }
            resume_button(ui, cx, r, key);
            session_actions::buttons(ui, cx, &r.id, &r.status);
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ag(id: &str, status: &str, live: Liveness, started: &str) -> Agent {
        Agent {
            row: SessionRow {
                id: id.into(),
                status: status.into(),
                started_at: Some(started.into()),
                ..Default::default()
            },
            live,
            last_event_at: None,
            last_line: None,
        }
    }

    #[test]
    fn order_and_groups() {
        let mut v = vec![
            ag("done", "done", Liveness::Done, "2026-11-14T10:09:00Z"),
            ag(
                "work-old",
                "running",
                Liveness::Working,
                "2026-11-14T10:00:00Z",
            ),
            ag(
                "work-new",
                "running",
                Liveness::Working,
                "2026-11-14T10:05:00Z",
            ),
            ag(
                "silent",
                "running",
                Liveness::Silent,
                "2026-11-14T10:01:00Z",
            ),
            ag("ask", "running", Liveness::Awaiting, "2026-11-14T10:02:00Z"),
            ag("stuck", "running", Liveness::Stuck, "2026-11-14T10:03:00Z"),
            ag("queued", "queued", Liveness::Queued, "2026-11-14T10:08:00Z"),
        ];
        sort_agents(&mut v);
        let ids: Vec<_> = v.iter().map(|a| a.row.id.as_str()).collect();
        assert_eq!(
            ids,
            ["ask", "stuck", "silent", "work-new", "work-old", "queued", "done"]
        );
        let groups: Vec<_> = v.iter().map(|a| group_of(a.live)).collect();
        assert_eq!(groups[..3], [Group::Needs; 3]);
        assert_eq!(groups[3..6], [Group::Quiet; 3]);
        assert_eq!(groups[6], Group::Ended);
    }

    #[test]
    fn visibility_window() {
        let end = "2026-11-14T10:00:00Z";
        let t = parse_rfc3339(end).unwrap();
        let row = |status: &str, ended: Option<&str>| SessionRow {
            status: status.into(),
            ended_at: ended.map(Into::into),
            ..Default::default()
        };
        assert!(is_visible(&row("running", None), t));
        assert!(is_visible(&row("queued", None), t));
        for s in ["starting", "waiting_user", "cancelling"] {
            assert!(is_visible(&row(s, None), t), "{s}");
        }
        assert!(is_visible(&row("done", Some(end)), t + ENDED_WINDOW_MS));
        assert!(!is_visible(
            &row("done", Some(end)),
            t + ENDED_WINDOW_MS + 1.0
        ));
        assert!(!is_visible(&row("failed", None), t));
    }
}
