//! Page « Board »: 9 columns, kind / search / route / milestone / label filters, card actions, forced moves.
//! Port of `aidp-studio/src/pages/board/**`; the pure rules live in `columns.rs`.
mod card;
pub mod columns;

use crate::api::{
    keys,
    types::{DispatcherState, List, QueueEntry, Ticket},
};
use crate::cx::Cx;
use crate::format;
use crate::store::State;
use crate::theme;
use crate::tickets::COLUMNS;
use crate::ui::{self, Tone};
use card::{Cmd, Confirm, Cost, Env};
use columns::{
    build_board, filter_options, force_targets_for, kind_counts, ticket_number, Col, Filters, Kind,
    ROUTES,
};
use egui::{RichText, Ui};
use serde_json::json;
use std::cell::Cell;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

const COL_MIN: f32 = 220.0;
const COL_MAX: f32 = 320.0;
const COL_PREF: f32 = 264.0;
const STRIP_W: f32 = 36.0;
const ACTIVE_FLOW: [&str; 4] = ["running", "pausing", "waiting_human", "waiting_external"];

/// Everything derived from the ticket list and the filters; rebuilt only when one of them changes.
struct Cache {
    src: Arc<List<Ticket>>,
    filters: Filters,
    board: [Vec<usize>; 9],
    counts: [usize; 3],
    milestones: Vec<String>,
    labels: Vec<String>,
    shown: usize,
    active_flows: usize,
}

enum Dialog {
    Confirm(Confirm),
    /// Ticket key, chosen target index (into `force_targets_for`).
    Force(String, Option<usize>),
}

#[derive(Default)]
pub struct BoardPage {
    filters: Filters,
    inited: bool,
    kind_saved: Kind,
    cache: Option<Cache>,
    dialog: Option<Dialog>,
    /// `(abort action id, ticket key)`: once the abort is done, the ticket goes back to test.
    chain: Option<(String, String)>,
}

fn plural(n: usize, word: &str) -> String {
    format!("{n} {word}{}", if n > 1 { "s" } else { "" })
}

impl BoardPage {
    pub fn ui(&mut self, ui: &mut Ui, cx: &mut Cx) {
        if !self.inited {
            self.inited = true;
            self.filters.kind = Kind::parse(cx.prefs().get("board/kind").unwrap_or(""));
            self.kind_saved = self.filters.kind;
        }
        if self.kind_saved != self.filters.kind {
            self.kind_saved = self.filters.kind;
            cx.prefs().set("board/kind", self.filters.kind.id());
        }
        self.run_chain(cx);
        let tickets = cx.get::<List<Ticket>>(keys::TICKET_LIST, "/tickets");
        let queue = cx.get::<List<QueueEntry>>(keys::QUEUE_LIST, "/queue");
        let costs = cx.get::<HashMap<String, Cost>>("tickets/costs", "/tickets/costs");
        let dispatcher = cx.get::<DispatcherState>(keys::DISPATCHER, "/dispatcher");
        let attention = crate::pages::issue::board_attention(cx);
        let paused = dispatcher
            .data
            .as_ref()
            .is_some_and(|d| d.paused || d.mode == "paused");

        if let Some(list) = &tickets.data {
            self.refresh(list);
        }
        self.header(ui, cx, tickets.data.is_some(), paused);
        if let Some(list) = tickets.data.as_ref().filter(|_| self.cache.is_some()) {
            self.filter_row(ui, list);
        }
        if let (Some(e), State::Error) = (&tickets.error, tickets.state) {
            ui.horizontal(|ui| {
                ui.colored_label(Tone::Danger.color(), format!("Tickets illisibles : {e}"));
                if ui.button("Réessayer").clicked() {
                    cx.store.retry(keys::TICKET_LIST);
                }
            });
        }
        let mut cmds = Vec::new();
        match (&tickets.data, &self.cache) {
            (Some(list), Some(cache)) => {
                let empty = HashMap::new();
                let live = Cell::new(false);
                let env = Env {
                    attention: &attention,
                    costs: costs.data.as_deref().unwrap_or(&empty),
                    queue: queue.data.as_deref().map_or(&[], |q| q.0.as_slice()),
                    actions: &*cx.actions,
                    now: format::now_ms(),
                    live: &live,
                };
                columns_ui(ui, &list.0, cache, &env, &mut cmds);
                if live.get() {
                    // The elapsed label moves by the minute: one repaint a minute, not an animation.
                    ui.ctx().request_repaint_after(Duration::from_secs(60));
                }
            }
            (None, _) if tickets.state == State::Loading => ui::muted(ui, "Chargement…"),
            _ => {}
        }
        for c in cmds {
            self.run(cx, c);
        }
        self.dialogs(cx);
    }

    fn refresh(&mut self, list: &Arc<List<Ticket>>) {
        if self
            .cache
            .as_ref()
            .is_some_and(|c| Arc::ptr_eq(&c.src, list) && c.filters == self.filters)
        {
            return;
        }
        let t = &list.0;
        let (milestones, labels) = filter_options(t);
        let board = build_board(t, &self.filters);
        self.cache = Some(Cache {
            src: list.clone(),
            filters: self.filters.clone(),
            shown: board.iter().map(Vec::len).sum(),
            counts: kind_counts(t, &self.filters),
            board,
            milestones,
            labels,
            active_flows: t
                .iter()
                .filter(|x| {
                    x.flow_summary
                        .as_ref()
                        .is_some_and(|f| ACTIVE_FLOW.contains(&f.status.as_str()))
                })
                .count(),
        });
    }

    fn header(&mut self, ui: &mut Ui, cx: &mut Cx, loaded: bool, paused: bool) {
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            if let (true, Some(c)) = (loaded, &self.cache) {
                let filtering = if self.filters.active() {
                    " affichés"
                } else {
                    ""
                };
                ui::muted(
                    ui,
                    &format!(
                        "{}{filtering} · {} actif{}",
                        plural(c.shown, "ticket"),
                        plural(c.active_flows, "flow"),
                        if c.active_flows > 1 { "s" } else { "" }
                    ),
                );
            }
            ui.add_space(theme::GAP);
            cx.action_button(
                ui,
                "board:sync",
                "Sync GitHub",
                "/tickets/sync?source=github",
                None,
                Some("Synchronisation lancée"),
            );
            if paused {
                cx.action_button(
                    ui,
                    "board:resume",
                    "Reprendre le dispatcher",
                    "/dispatcher/resume",
                    None,
                    Some("Dispatcher repris"),
                );
            } else {
                cx.action_button(
                    ui,
                    "board:pause",
                    "Pause du dispatcher",
                    "/dispatcher/pause",
                    Some(json!({ "paused": true })),
                    Some("Dispatcher en pause"),
                );
            }
            ui::pill(
                ui,
                if paused {
                    "Dispatcher en pause"
                } else {
                    "Dispatcher actif"
                },
                if paused { Tone::Danger } else { Tone::Ok },
            );
            cx.action_button(
                ui,
                "board:tick",
                "Lancer un passage",
                "/dispatcher/tick",
                None,
                Some("Passage lancé"),
            );
        });
        ui.add_space(4.0);
    }

    fn filter_row(&mut self, ui: &mut Ui, _list: &Arc<List<Ticket>>) {
        let Some(c) = &self.cache else { return };
        let counts = c.counts;
        let (milestones, labels) = (c.milestones.clone(), c.labels.clone());
        ui.horizontal_wrapped(|ui| {
            segmented(
                ui,
                &mut self.filters.kind,
                &[(Kind::All, "Tous"), (Kind::Dev, "Dev"), (Kind::Bug, "Bugs")],
                counts,
            );
            ui::search_field(ui, &mut self.filters.query, "Titre ou #numéro", 140.0);
            let route_name = ROUTES
                .iter()
                .find(|r| r.0 == self.filters.route)
                .map_or("Toutes les routes", |r| r.1);
            pick(
                ui,
                "board:route",
                route_name,
                "Toutes les routes",
                &mut self.filters.route,
                ROUTES.iter().map(|r| (r.0, r.1)),
            );
            pick(
                ui,
                "board:milestone",
                &self.filters.milestone.clone(),
                "Tous les milestones",
                &mut self.filters.milestone,
                milestones.iter().map(|m| (m.as_str(), m.as_str())),
            );
            pick(
                ui,
                "board:label",
                &self.filters.label.clone(),
                "Tous les labels",
                &mut self.filters.label,
                labels.iter().map(|m| (m.as_str(), m.as_str())),
            );
            if self.filters.active() && ui.button("✕ Effacer les filtres").clicked() {
                self.filters = Filters::default();
            }
        });
        ui.add_space(theme::GAP);
    }

    /// Second half of « abort then back to test ».
    fn run_chain(&mut self, cx: &mut Cx) {
        use crate::actions::ActionState::{Done, Failed};
        let Some((id, key)) = self.chain.clone() else {
            return;
        };
        match cx.action_state(&id) {
            Done => {
                self.chain = None;
                self.run(cx, card::status(&key, "totest", card::to_test_body()));
            }
            Failed(_) => self.chain = None,
            _ => {}
        }
    }

    fn run(&mut self, cx: &mut Cx, cmd: Cmd) {
        match cmd {
            Cmd::Open(key) => cx.open_issue(&key),
            Cmd::OpenBeside(key) => cx.open_issue_beside(&key),
            Cmd::Post { id, path, body, ok } => cx.post(&id, &path, body, Some(ok)),
            Cmd::Confirm(c) => self.dialog = Some(Dialog::Confirm(c)),
            Cmd::RunDialog(key) => cx.open_ticket_run_dialog(&key),
            Cmd::Force(key) => self.dialog = Some(Dialog::Force(key, None)),
        }
    }

    fn dialogs(&mut self, cx: &mut Cx) {
        let ctx = cx.ctx;
        match self.dialog.take() {
            Some(Dialog::Confirm(c)) => {
                let mut answer = None;
                let close = ui::modal(ctx, "board:confirm", "Confirmer", |ui| {
                    ui.label(&c.text);
                    ui.add_space(theme::GAP);
                    ui.horizontal(|ui| {
                        if ui
                            .button(RichText::new("Confirmer").color(Tone::Danger.color()))
                            .clicked()
                        {
                            answer = Some(true);
                        }
                        if ui.button("Annuler").clicked() {
                            answer = Some(false);
                        }
                    });
                });
                match answer {
                    Some(true) => {
                        cx.post(&c.id, &c.path, c.body.clone(), Some(c.ok));
                        if let Some(key) = &c.then_to_test {
                            self.chain = Some((c.id.clone(), key.clone()));
                        }
                    }
                    Some(false) => {}
                    None if close => {}
                    None => self.dialog = Some(Dialog::Confirm(c)),
                }
            }
            Some(Dialog::Force(key, mut chosen)) => {
                let ticket = self
                    .cache
                    .as_ref()
                    .and_then(|c| c.src.0.iter().find(|t| t.key == key));
                let Some(ticket) = ticket else { return };
                let number = ticket_number(ticket);
                let options = force_targets_for(ticket);
                let mut next = None;
                let close = ui::modal(
                    ctx,
                    "board:force",
                    &format!("Forcer {number} vers…"),
                    |ui| {
                        for (i, (_, label)) in options.iter().enumerate() {
                            if ui.selectable_label(chosen == Some(i), *label).clicked() {
                                chosen = Some(i);
                            }
                        }
                        ui.add_space(theme::GAP);
                        ui.horizontal(|ui| {
                        if let Some((target, label)) = chosen.and_then(|i| options.get(i)) {
                            if ui
                                .button(RichText::new("Forcer").color(Tone::Danger.color()))
                                .clicked()
                            {
                                next = Some(Confirm {
                                    text: format!("Forcer {number} vers {label} ? Les étapes d'avant sont sautées."),
                                    id: format!("{key}:force"),
                                    path: format!("/tickets/{}/force", card::seg(&key)),
                                    body: Some(json!({ "target": target, "reason": "forcée depuis le front" })),
                                    ok: "Ticket déplacé",
                                    then_to_test: None,
                                });
                            }
                        }
                        if ui.button("Annuler").clicked() {
                            chosen = None;
                            next = None;
                        }
                    });
                    },
                );
                match next {
                    Some(c) => self.dialog = Some(Dialog::Confirm(c)),
                    None if close => {}
                    None => self.dialog = Some(Dialog::Force(key, chosen)),
                }
            }
            None => {}
        }
    }
}

/// Segmented control: raised pill on the active segment, count after each label.
fn segmented(ui: &mut Ui, cur: &mut Kind, items: &[(Kind, &str)], counts: [usize; 3]) {
    let t = theme::get();
    egui::Frame::new()
        .fill(t.card)
        .stroke(egui::Stroke::new(1.0, t.line))
        .corner_radius(8)
        .inner_margin(2)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            ui.horizontal(|ui| {
                for (i, (kind, label)) in items.iter().enumerate() {
                    let on = cur == kind;
                    let text =
                        RichText::new(format!("{label} {}", counts[i])).font(theme::medium(12.5));
                    let b = egui::Button::new(text.color(if on { t.ink } else { t.ink_soft }))
                        .fill(if on {
                            t.raised
                        } else {
                            egui::Color32::TRANSPARENT
                        })
                        .stroke(egui::Stroke::NONE)
                        .corner_radius(6)
                        .min_size(egui::vec2(0.0, 24.0));
                    if ui.add(b).clicked() {
                        *cur = *kind;
                    }
                }
            });
        });
}

/// Combo with an « all » entry; `current` empty = all.
fn pick<'a>(
    ui: &mut Ui,
    id: &str,
    shown: &str,
    all: &str,
    current: &mut String,
    options: impl Iterator<Item = (&'a str, &'a str)>,
) {
    egui::ComboBox::from_id_salt(id)
        .selected_text(if shown.is_empty() { all } else { shown })
        .show_ui(ui, |ui| {
            ui.selectable_value(current, String::new(), all);
            for (value, label) in options {
                ui.selectable_value(current, value.to_string(), label);
            }
        });
}

/// Column width for `cols` columns, all counted at full width (stable when columns empty or fill):
/// share the room when every column fits at `COL_MIN` or more, else a width that shows whole
/// columns and scrolls for the rest.
fn col_width(avail: f32, cols: usize) -> f32 {
    let gap = theme::CARD_GAP;
    if cols == 0 {
        return COL_PREF;
    }
    let fixed = (cols - 1) as f32 * gap;
    let shared = (avail - fixed) / cols as f32;
    if shared >= COL_MIN {
        return shared.floor().min(COL_MAX);
    }
    let n = ((avail + gap) / (COL_MIN + gap)).floor().max(1.0);
    ((avail - (n - 1.0) * gap) / n)
        .floor()
        .clamp(COL_MIN, COL_MAX)
}

fn columns_ui(ui: &mut Ui, tickets: &[Ticket], cache: &Cache, env: &Env, out: &mut Vec<Cmd>) {
    let h = ui.available_height().max(120.0);
    let col_w = col_width(ui.available_width(), COLUMNS.len());
    egui::ScrollArea::horizontal()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = theme::CARD_GAP;
            ui.horizontal_top(|ui| {
                for (n, col) in COLUMNS.iter().enumerate() {
                    let label = col.label();
                    let idx = &cache.board[col.index()];
                    ui.push_id(n, |ui| {
                        if idx.is_empty() {
                            strip(ui, *col, label, h);
                            return;
                        }
                        let top_down = egui::Layout::top_down(egui::Align::Min);
                        ui.allocate_ui_with_layout(egui::vec2(col_w, h), top_down, |ui| {
                            ui.set_width(col_w);
                            ui.horizontal(|ui| {
                                ui.add_space(4.0);
                                let (r, _) = ui.allocate_exact_size(
                                    egui::vec2(8.0, 14.0),
                                    egui::Sense::hover(),
                                );
                                ui.painter()
                                    .circle_filled(r.center(), 4.0, col.tone().color());
                                ui.label(RichText::new(label).font(theme::bold(12.5)));
                                ui::muted(ui, &idx.len().to_string());
                            });
                            ui.add_space(2.0);
                            ui.spacing_mut().item_spacing.y = 10.0;
                            ui::virtual_list(ui, card::ROW_H, idx.len(), |ui, i| {
                                card::draw(ui, &tickets[idx[i]], env, out);
                            });
                        });
                    });
                }
            });
        });
}

/// An empty column folds into a thin rail: dot and the label written upwards.
fn strip(ui: &mut Ui, col: Col, label: &str, h: f32) {
    let t = theme::get();
    let (rect, r) = ui.allocate_exact_size(egui::vec2(STRIP_W, h), egui::Sense::hover());
    ui.painter().rect_filled(rect, theme::RADIUS, t.panel);
    ui.painter().circle_filled(
        egui::pos2(rect.center().x, rect.top() + 14.0),
        3.0,
        col.tone().color(),
    );
    let galley = ui.painter().layout_no_wrap(
        label.to_string(),
        egui::FontId::proportional(theme::SIZE_SMALL),
        t.ink_faint,
    );
    let pos = egui::pos2(
        rect.center().x - galley.size().y / 2.0,
        rect.top() + 28.0 + galley.size().x,
    );
    ui.painter().add(
        egui::epaint::TextShape::new(pos, galley, t.ink_faint)
            .with_angle(-std::f32::consts::FRAC_PI_2),
    );
    r.on_hover_text(label);
}

#[cfg(test)]
mod col_tests {
    use super::*;

    #[test]
    fn col_width_shares_or_scrolls() {
        // Assez de place : on partage (cols = 3, gap 12) puis plafond COL_MAX.
        assert_eq!(col_width(10_000.0, 3), COL_MAX);
        assert_eq!(col_width(1148.0, 5), 220.0); // (1148 - 48) / 5 = 220 pile
                                                 // Défilement : n = floor((avail + 12) / 232) colonnes entières.
        assert_eq!(col_width(536.0, 5), 262.0); // n = 2, (536 - 12) / 2
        assert_eq!(col_width(1104.0, 5), 267.0); // n = 4, (1104 - 36) / 4
        assert_eq!(col_width(100.0, 5), COL_MIN); // n = 1, clampé
    }
}
