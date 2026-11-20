//! Page « Accueil » (port of `aidp-studio/src/pages/home`).
pub mod columns;
pub mod summary;

use crate::api::types::{
    DispatcherBudget, InboxEntry, List, Project, RateLimitSnapshot, Ticket, UnityStatus,
};
use crate::api::{keys, types::ticket_label};
use crate::cx::Cx;
use crate::nav::Route;
use crate::pages::inbox::{
    groups::group_inbox,
    items::{all_rows, draw_row, seg, Drafts},
};
use crate::tickets::route_of;
use crate::ui::gauge;
use crate::{format, theme, ui};
use columns::{ticket_number, Column};
use egui::{RichText, Sense, Ui};
use summary::{pipeline_segments, summarize, Summary};
use ui::Tone;

/// Inbox rows shown on the home page before « Tout voir ».
pub const HOME_INBOX_MAX: usize = 5;

#[derive(Default)]
pub struct HomePage {
    drafts: Drafts,
}

fn tile(ui: &mut Ui, label: &str, value: usize, tone: Tone, hint: &str) -> bool {
    let t = theme::get();
    let r = egui::Frame::new()
        .fill(t.card)
        .stroke(egui::Stroke::new(1.0, t.line))
        .corner_radius(theme::RADIUS)
        .inner_margin(theme::PAD as i8)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(label).small().color(t.ink_faint));
            ui.label(
                RichText::new(value.to_string())
                    .size(24.0)
                    .family(crate::theme::bold_family())
                    .color(if value == 0 {
                        t.ink_faint
                    } else {
                        tone.color()
                    }),
            );
            ui.label(RichText::new(hint).small().color(t.ink_faint));
        })
        .response
        .interact(Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    r.clicked()
}

fn card_head(ui: &mut Ui, title: &str, aside: &str) -> bool {
    let mut clicked = false;
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).family(crate::theme::bold_family()));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            clicked = ui.link(RichText::new(aside).small()).clicked();
        });
    });
    clicked
}

fn plural_s(n: usize, one: &str, many: &str) -> String {
    if n > 1 { many } else { one }.to_string()
}

fn flow_status(s: &str) -> (&str, Tone) {
    match s {
        "running" => ("en cours", Tone::Accent),
        "pausing" => ("mise en pause", Tone::Muted),
        "waiting_human" => ("décision attendue", Tone::Warn),
        "waiting_external" => ("attend un hôte", Tone::Muted),
        other => (other, Tone::Muted),
    }
}

fn verdict_meaning(v: &str) -> (&str, Tone) {
    match v {
        "allow" => ("lancements autorisés", Tone::Ok),
        "conservative" => ("prudent", Tone::Warn),
        "wait" => ("attend une fenêtre", Tone::Warn),
        "paused" => ("dispatcher en pause", Tone::Danger),
        "" => ("pas encore de tick", Tone::Muted),
        other => (other, Tone::Muted),
    }
}

impl HomePage {
    pub fn ui(&mut self, ui: &mut Ui, cx: &mut Cx) {
        let tickets = cx.get::<List<Ticket>>(keys::TICKET_LIST, "/tickets");
        let inbox = cx.get::<List<InboxEntry>>(keys::INBOX, "/inbox");
        let projects = cx.get::<List<Project>>(keys::PROJECTS, "/projects");
        let none = List::default();
        let list = tickets.data.as_deref().unwrap_or(&none);
        let entries = inbox.data.as_deref().map_or(&[][..], |l| &l.0[..]);
        let sum = summarize(&list.0);
        let groups = group_inbox(entries, &list.0);
        let inbox_count = groups.total();
        let rows = all_rows(&groups);
        let tracked = format!("{} tickets suivis", sum.total);
        let subtitle = match projects.data.as_deref().and_then(|p| p.0.first()) {
            Some(p) => format!("{} · {tracked}", p.name),
            None => tracked,
        };
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui::page_title(ui, "Accueil");
                ui::muted(ui, &subtitle);
                ui.add_space(theme::GAP);
                if ui::query_ui(ui, &tickets, |_, _| {}) {
                    cx.store.retry(keys::TICKET_LIST);
                }
                self.tiles(ui, cx, &sum, inbox_count);
                ui.add_space(theme::GAP);
                pipeline(ui, cx, &sum);
                ui.add_space(theme::GAP);
                let total = ui.available_width();
                let right = (total * 0.32).clamp(280.0, 352.0);
                let left = total - right - theme::GAP * 2.0;
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(left);
                        ui::card(ui, |ui| {
                            ui.set_width(ui.available_width());
                            let aside = if inbox_count > HOME_INBOX_MAX {
                                format!("Tout voir ({inbox_count})")
                            } else {
                                "Inbox".into()
                            };
                            if card_head(ui, "À décider", &aside) {
                                cx.go(Route::Inbox);
                            }
                            if inbox.data.is_none() {
                                ui::muted(ui, "Chargement…");
                            } else if inbox_count == 0 {
                                ui::muted(ui, "Rien n'attend de décision.");
                            }
                            for row in rows.iter().take(HOME_INBOX_MAX) {
                                draw_row(ui, cx, &mut self.drafts, row);
                            }
                        });
                        ui.add_space(theme::GAP);
                        active_card(ui, cx, &list.0, &sum, tickets.data.is_none());
                    });
                    ui.vertical(|ui| {
                        ui.set_width(right);
                        budget_card(ui, cx);
                        ui.add_space(theme::GAP);
                        unity_card(ui, cx);
                    });
                });
            });
    }

    fn tiles(&self, ui: &mut Ui, cx: &mut Cx, s: &Summary, inbox: usize) {
        let blocked = s.count(Column::Blocked) + s.count(Column::Triage);
        let ready = s.count(Column::Ready) + s.count(Column::Queued);
        let waiting_hint = if s.waiting > 0 {
            format!(
                "{} {} une décision",
                s.waiting,
                plural_s(s.waiting, "attend", "attendent")
            )
        } else {
            "flows actifs".into()
        };
        let mut go = None;
        ui.columns(5, |c| {
            let tiles: [(&str, usize, Tone, String, Route); 5] = [
                (
                    "À décider",
                    inbox,
                    Tone::Warn,
                    "merges, questions, blocages".into(),
                    Route::Inbox,
                ),
                (
                    "En cours",
                    s.active.len(),
                    Tone::Accent,
                    waiting_hint,
                    Route::Board,
                ),
                (
                    "À merger",
                    s.count(Column::Merge),
                    Tone::Ok,
                    "PR prêtes".into(),
                    Route::Board,
                ),
                (
                    "Bloquées",
                    blocked,
                    Tone::Danger,
                    "bloquées et triage".into(),
                    Route::Board,
                ),
                (
                    "Prêtes",
                    ready,
                    Tone::Muted,
                    "prêtes et en file".into(),
                    Route::Board,
                ),
            ];
            for (ui, (label, v, tone, hint, route)) in c.iter_mut().zip(tiles) {
                if tile(ui, label, v, tone, &hint) {
                    go = Some(route);
                }
            }
        });
        if let Some(r) = go {
            cx.go(r);
        }
    }
}

/// The columns as one bar: how the work is spread. Static painter shapes.
fn pipeline(ui: &mut Ui, cx: &mut Cx, s: &Summary) {
    let t = theme::get();
    ui::card(ui, |ui| {
        ui.set_width(ui.available_width());
        if card_head(ui, "Pipeline", "Ouvrir le board") {
            cx.go(Route::Board);
        }
        let seg = pipeline_segments(s);
        if seg.is_empty() {
            ui.label(
                RichText::new("Aucun ticket visible.")
                    .small()
                    .color(t.ink_faint),
            );
            return;
        }
        let (rect, _) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 10.0), Sense::hover());
        ui.painter().rect_filled(rect, 5, t.raised);
        let mut x = rect.min.x;
        for (i, sg) in seg.iter().enumerate() {
            let w = rect.width() * sg.percent as f32 / 100.0;
            let r = egui::Rect::from_min_size(
                egui::pos2(x, rect.min.y),
                egui::vec2((w - 1.0).max(1.0), 10.0),
            );
            ui.painter().rect_filled(r, 0, sg.column.tone().color());
            ui.interact(r, ui.id().with(("pipe", i)), Sense::hover())
                .on_hover_text(format!("{} : {}", sg.label, sg.count));
            x += w;
        }
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            for sg in &seg {
                ui.label(RichText::new("•").color(sg.column.tone().color()));
                ui.label(RichText::new(sg.label).small().color(t.ink_muted));
                ui.label(
                    RichText::new(sg.count.to_string())
                        .small()
                        .family(crate::theme::bold_family()),
                );
                ui.add_space(6.0);
            }
        });
    });
}

fn active_card(ui: &mut Ui, cx: &mut Cx, list: &[Ticket], s: &Summary, loading: bool) {
    let t = theme::get();
    let now = format::now_ms();
    ui::card(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(RichText::new("En cours").family(crate::theme::bold_family()));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui::muted(ui, &s.active.len().to_string());
            });
        });
        if loading {
            ui::muted(ui, "Chargement…");
        } else if s.active.is_empty() {
            ui::muted(ui, "Aucun flow actif.");
            if ui.button("Lancer depuis le board").clicked() {
                cx.go(Route::Board);
            }
        }
        for &i in &s.active {
            let tk = &list[i];
            let Some(f) = &tk.flow_summary else { continue };
            let (label, tone) = flow_status(&f.status);
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(route_of(tk).glyph())
                        .monospace()
                        .color(t.ink_faint),
                )
                .on_hover_text(route_of(tk).label());
                ui.label(
                    RichText::new(ticket_number(tk))
                        .monospace()
                        .small()
                        .color(t.ink_faint),
                );
                if ui.link(&tk.summary).clicked() {
                    cx.open_issue(&tk.key);
                }
                if let Some(step) = &f.step_id {
                    ui.label(RichText::new(step).monospace().small().color(t.ink_muted));
                }
                let el = format::elapsed(f.started_at.as_deref(), None, now);
                if !el.is_empty() {
                    ui.label(RichText::new(format!("⏱ {el}")).small().color(t.ink_faint));
                }
                ui::pill(ui, label, tone);
                if f.status == "running" {
                    let id = format!("flow-pause:{}", f.flow_key);
                    cx.action_button(
                        ui,
                        &id,
                        "Pause du flow",
                        &format!("/flows/{}/pause", seg(&f.flow_key)),
                        None,
                        None,
                    );
                    ui::settle::on_done(cx, &id, &[keys::TICKET_LIST]);
                }
            });
            ui.separator();
        }
    });
}

fn budget_card(ui: &mut Ui, cx: &mut Cx) {
    let budget = cx.get::<DispatcherBudget>(keys::DISPATCHER_BUDGET, "/dispatcher/budget");
    let needs_history = budget.data.as_deref().is_some_and(|b| b.live.is_none());
    let history = needs_history.then(|| {
        cx.get::<List<RateLimitSnapshot>>("usage/rate-limit-last", "/usage/rate-limit?limit=1")
    });
    let b = budget.data.as_deref();
    let inputs = gauge::gauge_inputs(
        b,
        history
            .as_ref()
            .and_then(|h| h.data.as_deref())
            .and_then(|l| l.0.first()),
    );
    let now = format::now_ms();
    ui::card(ui, |ui| {
        ui.set_width(ui.available_width());
        if card_head(ui, "Budget", "Détail") {
            cx.go(Route::Budget);
        }
        if ui::query_ui(ui, &budget, |_, _| {}) {
            cx.store.retry(keys::DISPATCHER_BUDGET);
        }
        gauge::gauge_large(ui, "5h", inputs.source, &inputs.five_hour, now);
        gauge::gauge_large(ui, "7j", inputs.source, &inputs.seven_day, now);
        let Some(b) = b else { return };
        let v = &b.verdict;
        let paused = v.verdict == "paused";
        let (label, tone) = verdict_meaning(&v.verdict);
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            let r = ui::pill(ui, label, tone);
            if !v.why.is_empty() {
                r.on_hover_text(&v.why);
            }
            if v.max_launches > 0 && !paused {
                ui::muted(
                    ui,
                    &format!(
                        "{} lancement{} max",
                        v.max_launches,
                        if v.max_launches > 1 { "s" } else { "" }
                    ),
                );
            }
            let (verb, text) = if paused {
                ("resume", "Reprendre le dispatcher")
            } else {
                ("pause", "Pause du dispatcher")
            };
            let id = format!("dispatcher:{verb}");
            cx.action_button(ui, &id, text, &format!("/dispatcher/{verb}"), None, None);
            ui::settle::on_done(cx, &id, &[keys::DISPATCHER_BUDGET, keys::DISPATCHER]);
        });
    });
}

fn unity_card(ui: &mut Ui, cx: &mut Cx) {
    let Some(p) = cx.scope() else { return };
    let key = format!("{}/{p}", keys::UNITY_STATUS);
    let qs = crate::pages::memory::query_string(&[("project", &p)]);
    let q = cx.get::<UnityStatus>(&key, &format!("/unity/status{qs}"));
    ui::card(ui, |ui| {
        ui.set_width(ui.available_width());
        if card_head(ui, "Unity", "Détail") {
            cx.go(Route::Unity);
        }
        if ui::query_ui(ui, &q, |_, _| {}) {
            cx.store.retry(&key);
        }
        let Some(s) = q.data.as_deref() else { return };
        egui::Grid::new("home-unity").num_columns(2).show(ui, |ui| {
            ui::muted(ui, "Éditeur");
            ui.horizontal(|ui| {
                crate::pages::unity::dot(
                    ui,
                    Some(true).filter(|_| s.editor.running),
                    if s.editor.running { "ouvert" } else { "fermé" },
                )
            });
            ui.end_row();
            ui::muted(ui, "Verrou");
            ui.label(unity_lock_text(s));
            ui.end_row();
            ui::muted(ui, "Compile");
            ui.horizontal_wrapped(|ui| match &s.last_compile {
                Some(c) => {
                    crate::pages::unity::dot(
                        ui,
                        Some(c.ok),
                        &crate::pages::unity::compile_headline(c),
                    );
                    ui::muted(ui, &format::datetime_iso(Some(&c.finished_at)));
                }
                None => ui::muted(ui, "aucune"),
            });
            ui.end_row();
        });
    });
}

pub fn unity_lock_text(s: &UnityStatus) -> String {
    if !s.lock.held {
        return "libre".into();
    }
    match &s.lock.holder {
        Some(h) => format!("{} · {}", ticket_label(&h.ticket_key), h.step_id),
        None => "pris, détenteur inconnu".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::types::{LockHolder, UnityLock};

    #[test]
    fn lock_text() {
        let mut s = UnityStatus::default();
        assert_eq!(unity_lock_text(&s), "libre");
        s.lock = UnityLock {
            held: true,
            holder: None,
        };
        assert_eq!(unity_lock_text(&s), "pris, détenteur inconnu");
        s.lock.holder = Some(LockHolder {
            ticket_key: "GH-214".into(),
            step_id: "compile".into(),
            ..Default::default()
        });
        assert_eq!(unity_lock_text(&s), "#214 · compile");
    }

    #[test]
    fn meanings() {
        assert_eq!(verdict_meaning("paused").1, Tone::Danger);
        assert_eq!(verdict_meaning("").0, "pas encore de tick");
        assert_eq!(flow_status("waiting_human").0, "décision attendue");
        assert_eq!(plural_s(2, "attend", "attendent"), "attendent");
    }
}
