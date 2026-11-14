//! A compact ticket card and its action menu (port of `TicketCard.tsx`, `BugBadge`, `RouteBadge`).
use super::columns::{
    blocked_reason, can_send_to_test, column_of, display_title, is_bug, route_of, ticket_number,
    Col,
};
use crate::actions::{ActionState, Actions};
use crate::api::types::{FlowSummary, QueueEntry, Ticket};
use crate::format;
use crate::theme;
use crate::ui::{self, Tone};
use egui::{text::LayoutJob, Align, Layout, RichText, Sense, TextFormat, Ui};
use serde::Deserialize;
use serde_json::{json, Value};
use std::cell::Cell;
use std::collections::HashMap;

/// Fixed card height: `virtual_list` lays out only the visible rows.
pub const ROW_H: f32 = 112.0;
const PAD: f32 = 10.0;

const ACTIVE_FLOW: [&str; 4] = ["running", "pausing", "waiting_human", "waiting_external"];

/// `GET /api/tickets/costs` entry (`reviewTurns` / `testTurns` / `turns` when the daemon says).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Cost {
    cost_usd: Option<f64>,
    tokens: Option<f64>,
    total_tokens: Option<f64>,
    totals: Option<Totals>,
    turns: Option<u32>,
    review_turns: Option<u32>,
    test_turns: Option<u32>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Totals {
    total_tokens: Option<f64>,
}

pub struct Env<'a> {
    pub costs: &'a HashMap<String, Cost>,
    pub queue: &'a [QueueEntry],
    pub attention: &'a std::collections::HashSet<String>,
    pub actions: &'a Actions,
    pub now: f64,
    /// Set when a card shows an elapsed time (the page then repaints once a minute).
    pub live: &'a Cell<bool>,
}

/// What a card asks the page to do (the page owns `Cx`).
pub enum Cmd {
    Open(String),
    OpenBeside(String),
    Post {
        id: String,
        path: String,
        body: Option<Value>,
        ok: &'static str,
    },
    Confirm(Confirm),
    Force(String),
    RunDialog(String),
}

pub struct Confirm {
    pub text: String,
    pub id: String,
    pub path: String,
    pub body: Option<Value>,
    pub ok: &'static str,
    /// After the call succeeds, put this ticket back in test.
    pub then_to_test: Option<String>,
}

/// `encodeURIComponent` for one path segment.
pub fn seg(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

pub fn to_test_body() -> Value {
    json!({"status":"in-progress","phase":"to-test","reason":"remis en test depuis le studio","force":true})
}
fn to_dev_body() -> Value {
    json!({"status":"todo","phase":"dev","reason":"remis en dev depuis le studio","force":true})
}

pub fn status(key: &str, verb: &str, body: Value) -> Cmd {
    Cmd::Post {
        id: format!("{key}:{verb}"),
        path: format!("/tickets/{}/status", seg(key)),
        body: Some(body),
        ok: "Statut mis à jour",
    }
}

fn post(key: &str, verb: &str, path: String, body: Option<Value>, ok: &'static str) -> Cmd {
    Cmd::Post {
        id: format!("{key}:{verb}"),
        path,
        body,
        ok,
    }
}

fn confirm(text: String, key: &str, verb: &str, path: String, ok: &'static str) -> Cmd {
    Cmd::Confirm(Confirm {
        text,
        id: format!("{key}:{verb}"),
        path,
        body: None,
        ok,
        then_to_test: None,
    })
}

/// Label and tone of a flow status worth showing on a card.
fn flow_pill(status: &str) -> Option<(&'static str, Tone)> {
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

/// Status icon of a card, as a tone: column first, then the flow, then the working columns.
fn icon_tone(t: &Ticket) -> Tone {
    let col = column_of(t);
    match col {
        Some(Col::Blocked) => return Tone::Danger,
        Some(Col::Merge | Col::Triage) => return Tone::Human,
        _ => {}
    }
    match t.flow_summary.as_ref().map(|f| f.status.as_str()) {
        Some("done" | "completed") => Tone::Ok,
        Some("failed" | "escalated" | "aborted") => Tone::Danger,
        Some("running" | "pausing" | "waiting_external") => Tone::Warn,
        Some("waiting_human") => Tone::Human,
        _ if matches!(col, Some(Col::Realisation | Col::Review | Col::Test)) => Tone::Warn,
        _ => Tone::Muted,
    }
}

pub fn cost_label(c: Option<&Cost>) -> String {
    let Some(c) = c else { return String::new() };
    let tokens = c
        .totals
        .as_ref()
        .and_then(|t| t.total_tokens)
        .or(c.total_tokens)
        .or(c.tokens)
        .filter(|t| *t > 0.0);
    match (c.cost_usd.filter(|u| *u > 0.0), tokens) {
        (Some(u), Some(t)) => format!("{} · {}", format::usd(u), format::tokens(t)),
        (Some(u), None) => format::usd(u),
        (None, Some(t)) => format::tokens(t),
        _ => String::new(),
    }
}

/// Review and test rounds: from the cost entry when it says, else the flow iteration.
pub fn turns_label(f: Option<&FlowSummary>, c: Option<&Cost>) -> String {
    let mut parts = Vec::new();
    if let Some(n) = c.and_then(|c| c.review_turns) {
        parts.push(format!("revue {n}"));
    }
    if let Some(n) = c.and_then(|c| c.test_turns) {
        parts.push(format!("test {n}"));
    }
    if parts.is_empty() {
        if let Some(n) = c.and_then(|c| c.turns) {
            parts.push(format!("{n} tours"));
        }
    }
    if parts.is_empty() {
        if let Some(f) = f.filter(|f| f.iteration > 1) {
            parts.push(format!("tour {}", f.iteration));
        }
    }
    parts.join(" · ")
}

fn route_tone(route: &str) -> (&'static str, Tone) {
    match route {
        "art" => ("Art", Tone::Human),
        "map" => ("Map", Tone::Ok),
        "doc" => ("Doc", Tone::Warn),
        _ => ("Code", Tone::Muted),
    }
}

pub fn draw(ui: &mut Ui, t: &Ticket, env: &Env, out: &mut Vec<Cmd>) {
    let th = theme::get();
    let w = ui.available_width();
    let bug = is_bug(t);
    let number = ticket_number(t);
    let hovered = ui.rect_contains_pointer(egui::Rect::from_min_size(
        ui.cursor().min,
        egui::vec2(w, ROW_H),
    ));
    let resp = ui
        .allocate_ui(egui::vec2(w, ROW_H), |ui| {
            egui::Frame::new()
                .fill(if hovered { th.raised } else { th.card })
                .stroke(egui::Stroke::new(1.0, th.line))
                .corner_radius(theme::RADIUS)
                .inner_margin(PAD)
                .show(ui, |ui| {
                    ui.set_width((w - 2.0 * PAD - 2.0).max(0.0));
                    ui.set_height(ROW_H - 2.0 * PAD - 2.0);
                    ui.shrink_clip_rect(ui.max_rect());
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.spacing_mut().interact_size.y = 20.0;
                    ui.horizontal(|ui| {
                        ui::dot(ui, icon_tone(t));
                        if env.attention.contains(&t.key) {
                            ui::pill(ui, "PR", Tone::Warn)
                                .on_hover_text("La PR demande votre attention");
                        }
                        ui.label(
                            RichText::new(&number)
                                .monospace()
                                .small()
                                .color(th.ink_faint),
                        );
                        let (label, tone) = route_tone(route_of(t).id());
                        ui::pill(ui, label, tone).on_hover_text(format!("Route {label}"));
                        if bug {
                            ui::pill(ui, "BUG", Tone::Danger)
                                .on_hover_text("Bug : lane dédiée, testé en priorité");
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().interact_size.y = 20.0;
                            ui.spacing_mut().button_padding = egui::vec2(6.0, 0.0);
                            ui.menu_button("…", |ui| {
                                ui.spacing_mut().interact_size.y = theme::BTN_H;
                                menu(ui, t, env, out)
                            })
                            .response
                            .on_hover_text(format!("Actions {number}"));
                        });
                    });
                    title(ui, t, out);
                    status_line(ui, t, env);
                });
        })
        .response;
    if bug {
        let r = resp.rect;
        ui.painter().rect_filled(
            egui::Rect::from_min_max(r.min, egui::pos2(r.min.x + 3.0, r.max.y)),
            egui::CornerRadius {
                nw: theme::RADIUS,
                sw: theme::RADIUS,
                ne: 0,
                se: 0,
            },
            Tone::Danger.color(),
        );
    }
}

/// Title on at most 2 lines; a click opens the issue.
fn title(ui: &mut Ui, t: &Ticket, out: &mut Vec<Cmd>) {
    let mut job = LayoutJob::single_section(
        display_title(&t.summary).to_string(),
        TextFormat {
            font_id: egui::TextStyle::Body.resolve(ui.style()),
            color: theme::get().ink,
            ..Default::default()
        },
    );
    job.wrap.max_rows = 2;
    let r = ui
        .add(egui::Label::new(job).sense(Sense::click()))
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(&t.summary);
    if r.clicked() {
        let beside = ui.input(|i| i.modifiers.command);
        out.push(if beside {
            Cmd::OpenBeside(t.key.clone())
        } else {
            Cmd::Open(t.key.clone())
        });
    }
    r.context_menu(|ui| {
        if ui.button("Ouvrir à côté").clicked() {
            out.push(Cmd::OpenBeside(t.key.clone()));
            ui.close_menu();
        }
    });
}

fn status_line(ui: &mut Ui, t: &Ticket, env: &Env) {
    let th = theme::get();
    let flow = t.flow_summary.as_ref();
    let reason = (column_of(t) == Some(Col::Blocked))
        .then(|| blocked_reason(t))
        .flatten();
    let step = flow
        .and_then(|f| f.step_id.as_deref().filter(|s| !s.is_empty()))
        .or_else(|| flow.and_then(|f| f.phase.as_deref().filter(|s| !s.is_empty())));
    let cost = env.costs.get(&t.key);
    ui.horizontal(|ui| {
        if let Some(r) = &reason {
            ui::pill(ui, r, Tone::Warn);
        } else if let Some((label, tone)) = flow.and_then(|f| flow_pill(&f.status)) {
            ui::pill(ui, label, tone);
        }
        if let Some(s) = step {
            ui.label(RichText::new(s).monospace().small().color(th.ink_soft));
        }
        if let Some(f) = flow.filter(|f| ACTIVE_FLOW.contains(&f.status.as_str())) {
            let el = format::elapsed(f.started_at.as_deref(), None, env.now);
            if !el.is_empty() {
                env.live.set(true);
                ui.label(RichText::new(el).small().color(th.ink_muted));
            }
        }
        for s in [cost_label(cost), turns_label(flow, cost)] {
            if !s.is_empty() {
                ui.label(RichText::new(s).small().color(th.ink_muted));
            }
        }
    });
}

fn menu(ui: &mut Ui, t: &Ticket, env: &Env, out: &mut Vec<Cmd>) {
    let key = t.key.as_str();
    let col = column_of(t);
    let flow = t.flow_summary.as_ref();
    let active = flow.is_some_and(|f| ACTIVE_FLOW.contains(&f.status.as_str()));
    let number = ticket_number(t);
    let step = flow.and_then(|f| f.step_id.as_deref().filter(|s| !s.is_empty()));
    let mut item = |ui: &mut Ui, label: &str, cmd: Cmd| {
        if ui.button(label).clicked() {
            out.push(cmd);
            ui.close_menu();
        }
    };
    let tpath = |verb: &str| format!("/tickets/{}/{verb}", seg(key));
    let fpath = |fk: &str, rest: &str| format!("/flows/{}/{rest}", seg(fk));

    if can_send_to_test(t) && env.actions.state(&format!("{key}:totest")) != ActionState::Pending {
        item(
            ui,
            "Envoyer en test",
            status(
                key,
                "totest",
                json!({"status": t.status, "phase": "to-test", "reason": "envoyée en test depuis le front"}),
            ),
        );
    }
    if matches!(col, Some(Col::Triage | Col::Blocked)) {
        item(
            ui,
            "Rendre prête",
            status(
                key,
                "ready",
                json!({"status": "todo", "reason": "rendue prête depuis le front"}),
            ),
        );
    }
    let start = || {
        post(
            key,
            "start",
            tpath("start"),
            Some(json!({})),
            "Ticket lancé",
        )
    };
    if matches!(col, Some(Col::Ready | Col::Queued)) {
        item(ui, "Lancer maintenant", start());
        item(ui, "Lancer un run…", Cmd::RunDialog(key.to_string()));
    }
    if col == Some(Col::Queued) {
        let queued = env.queue.iter().find(|e| e.target.as_deref() == Some(key));
        let cmd = match queued {
            Some(e) => post(
                key,
                "promote",
                format!("/queue/{}/promote", seg(&e.id)),
                None,
                "Priorité montée",
            ),
            None => start(),
        };
        item(ui, "Monter en priorité", cmd);
    }
    if let Some(f) = flow {
        if active {
            item(
                ui,
                "Pause du flow",
                post(
                    key,
                    "pause",
                    fpath(&f.flow_key, "pause"),
                    None,
                    "Flow en pause",
                ),
            );
        }
        if matches!(f.status.as_str(), "paused" | "pausing") {
            item(
                ui,
                "Reprendre le flow",
                post(
                    key,
                    "resume",
                    fpath(&f.flow_key, "resume"),
                    None,
                    "Flow repris",
                ),
            );
        }
        if let (true, Some(s)) = (active, step) {
            item(
                ui,
                "Skip l'étape",
                confirm(
                    format!("Passer l'étape {s} ?"),
                    key,
                    "skip",
                    fpath(&f.flow_key, &format!("steps/{}/skip", seg(s))),
                    "Étape passée",
                ),
            );
        }
        if let (Some(s), "failed" | "escalated") = (step, f.status.as_str()) {
            item(
                ui,
                "Relancer l'étape",
                post(
                    key,
                    "retry",
                    fpath(&f.flow_key, &format!("steps/{}/retry", seg(s))),
                    None,
                    "Étape relancée",
                ),
            );
        }
    }
    recovery(ui, t, col, &mut item);
    item(ui, "Forcer vers…", Cmd::Force(key.to_string()));
    item(
        ui,
        "Annuler",
        confirm(
            format!("Annuler {number} ?"),
            key,
            "cancel",
            tpath("cancel"),
            "Ticket annulé",
        ),
    );
}

/// « Débloquer »: abort the flow / put the ticket back in test or dev; only when blocked, dead or pausing.
fn recovery(ui: &mut Ui, t: &Ticket, col: Option<Col>, item: &mut impl FnMut(&mut Ui, &str, Cmd)) {
    let key = t.key.as_str();
    let flow = t.flow_summary.as_ref();
    let status = flow.map_or("", |f| f.status.as_str());
    let needed = col == Some(Col::Blocked)
        || matches!(status, "failed" | "escalated" | "aborted" | "pausing");
    if !needed {
        return;
    }
    let number = ticket_number(t);
    let abortable = matches!(
        status,
        "running"
            | "pausing"
            | "paused"
            | "waiting_human"
            | "waiting_external"
            | "failed"
            | "escalated"
    );
    let abort_path = |fk: &str| format!("/flows/{}/abort", seg(fk));
    if let (Some(f), true) = (flow, abortable) {
        item(
            ui,
            "Annuler le flow et remettre en test",
            Cmd::Confirm(Confirm {
                text: format!("Annuler le flow de {number} puis le remettre en test ?"),
                id: format!("{key}:abort-test"),
                path: abort_path(&f.flow_key),
                body: None,
                ok: "Flow annulé",
                then_to_test: Some(key.to_string()),
            }),
        );
    }
    item(
        ui,
        "Remettre en test",
        status_cmd(key, "totest", to_test_body()),
    );
    item(
        ui,
        "Remettre en dev",
        status_cmd(key, "todev", to_dev_body()),
    );
    if let (Some(f), true) = (flow, abortable) {
        item(
            ui,
            "Annuler le flow",
            confirm(
                format!("Annuler le flow de {number} ?"),
                key,
                "abort",
                abort_path(&f.flow_key),
                "Flow annulé",
            ),
        );
    }
}

fn status_cmd(key: &str, verb: &str, body: Value) -> Cmd {
    status(key, verb, body)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cost(usd: Option<f64>, tokens: Option<f64>) -> Cost {
        Cost {
            cost_usd: usd,
            tokens,
            ..Default::default()
        }
    }

    #[test]
    fn cost_labels() {
        assert_eq!(cost_label(None), "");
        assert_eq!(cost_label(Some(&cost(None, None))), "");
        assert_eq!(cost_label(Some(&cost(Some(0.0), Some(0.0)))), "");
        assert_eq!(cost_label(Some(&cost(None, Some(1500.0)))), "1,5 k tok");
        let both = cost_label(Some(&cost(Some(1.5), Some(2000.0))));
        assert!(both.contains(" · ") && both.ends_with("2 k tok"), "{both}");
        let nested: Cost =
            serde_json::from_str(r#"{"costUsd":null,"totals":{"totalTokens":3000}}"#).unwrap();
        assert_eq!(cost_label(Some(&nested)), "3 k tok");
    }

    #[test]
    fn turns() {
        let f = FlowSummary {
            iteration: 3,
            ..Default::default()
        };
        assert_eq!(turns_label(Some(&f), None), "tour 3");
        let c: Cost = serde_json::from_str(r#"{"reviewTurns":2,"testTurns":1,"turns":9}"#).unwrap();
        assert_eq!(turns_label(Some(&f), Some(&c)), "revue 2 · test 1");
        let c: Cost = serde_json::from_str(r#"{"turns":9}"#).unwrap();
        assert_eq!(turns_label(None, Some(&c)), "9 tours");
        assert_eq!(turns_label(None, None), "");
    }

    #[test]
    fn segments_are_encoded() {
        assert_eq!(seg("GH-12"), "GH-12");
        assert_eq!(seg("a b/c"), "a%20b%2Fc");
    }
}
