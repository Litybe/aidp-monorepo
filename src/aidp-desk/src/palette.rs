//! Command palette (Ctrl+K, `/`, `?`): pages, global actions, ticket search. Pure matching + one modal.
use crate::api::{
    keys,
    types::{DispatcherBudget, DispatcherState, List, Ticket},
};
use crate::cx::Cx;
use crate::forms::ticket_number;
use crate::nav::{Route, NAV_ITEMS};
use crate::panes::{Dir, PaneCmd};
use crate::theme;
use egui::{Context, Key, Modifiers, RichText};

pub const MAX_TICKETS: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    NewRun,
    Sync,
    Dispatcher,
    Pane(crate::panes::PaneCmd),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    Page(Route),
    Action(Action),
    Ticket(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Page,
    Action,
    Ticket,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub kind: Kind,
    pub label: String,
    pub hint: String,
    pub target: Target,
}

/// Lowercase, French accents removed.
pub fn normalize(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|c| match c {
            'à' | 'â' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' => 'i',
            'ô' | 'ö' => 'o',
            'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'ÿ' => 'y',
            c => c,
        })
        .collect()
}

/// Every word of the query appears somewhere in the text (accents and case ignored).
pub fn matches(query: &str, text: &str) -> bool {
    let hay = normalize(text);
    normalize(query).split_whitespace().all(|w| hay.contains(w))
}

fn page_items() -> impl Iterator<Item = Item> {
    NAV_ITEMS.iter().map(|i| Item {
        kind: Kind::Page,
        label: i.label.into(),
        hint: i.key.map_or(String::new(), |k| format!("g {k}")),
        target: Target::Page(i.route.clone()),
    })
}

fn action_items(paused: bool) -> [Item; 10] {
    let a = |label: &str, action| Item {
        kind: Kind::Action,
        label: label.into(),
        hint: "action".into(),
        target: Target::Action(action),
    };
    [
        a("Nouveau run…", Action::NewRun),
        a("Synchroniser GitHub", Action::Sync),
        a(
            if paused {
                "Reprendre le dispatcher"
            } else {
                "Mettre le dispatcher en pause"
            },
            Action::Dispatcher,
        ),
        a(
            "Scinder à droite (Ctrl+\\)",
            Action::Pane(PaneCmd::Split(Dir::Right)),
        ),
        a(
            "Scinder vers le bas (Ctrl+Maj+\\)",
            Action::Pane(PaneCmd::Split(Dir::Down)),
        ),
        a("Fermer le volet (Ctrl+Maj+W)", Action::Pane(PaneCmd::Close)),
        a(
            "Agrandir / restaurer le volet (Ctrl+Maj+M)",
            Action::Pane(PaneCmd::Maximize),
        ),
        a("Nouvel onglet (Ctrl+Maj+T)", Action::Pane(PaneCmd::NewTab)),
        a(
            "Onglet suivant (Ctrl+PageSuiv)",
            Action::Pane(PaneCmd::NextTab),
        ),
        a(
            "Onglet précédent (Ctrl+PagePréc)",
            Action::Pane(PaneCmd::PrevTab),
        ),
    ]
}

fn ticket_items(tickets: &[Ticket], query: &str) -> Vec<Item> {
    let q = query.trim();
    if q.is_empty() {
        return vec![];
    }
    let wanted = q.strip_prefix('#').unwrap_or(q);
    tickets
        .iter()
        .filter(|t| {
            let n = ticket_number(t);
            n.trim_start_matches('#').starts_with(wanted)
                || matches(q, &format!("{n} {}", t.summary))
        })
        .take(MAX_TICKETS)
        .map(|t| Item {
            kind: Kind::Ticket,
            label: t.summary.clone(),
            hint: ticket_number(t),
            target: Target::Ticket(t.key.clone()),
        })
        .collect()
}

/// The list the palette shows for `query`: pages and actions filtered, then matching tickets.
pub fn build_items(query: &str, tickets: &[Ticket], paused: bool) -> Vec<Item> {
    let q = query.trim();
    let mut items: Vec<Item> = page_items()
        .chain(action_items(paused))
        .filter(|i| q.is_empty() || matches(q, &i.label))
        .collect();
    items.extend(ticket_items(tickets, query));
    items
}

#[derive(Default)]
pub struct Palette {
    query: String,
    index: usize,
}

impl Palette {
    pub fn reset(&mut self) {
        self.query.clear();
        self.index = 0;
    }

    /// Draws the modal; true when it must close (Escape, outside click, or an item was picked and run).
    pub fn show(&mut self, ctx: &Context, cx: &mut Cx) -> bool {
        let tickets = cx.get::<List<Ticket>>(keys::TICKET_LIST, "/tickets").data;
        let manual = cx
            .get::<DispatcherState>(keys::DISPATCHER, "/dispatcher")
            .data
            .is_some_and(|d| d.paused);
        let budget = cx
            .get::<DispatcherBudget>(keys::DISPATCHER_BUDGET, "/dispatcher/budget")
            .data
            .is_some_and(|b| b.verdict.verdict == "paused");
        let paused = manual || budget;
        let items = build_items(
            &self.query,
            tickets.as_deref().map_or(&[][..], |l| &l.0[..]),
            paused,
        );
        let (down, up, enter) = ctx.input_mut(|i| {
            (
                i.consume_key(Modifiers::NONE, Key::ArrowDown),
                i.consume_key(Modifiers::NONE, Key::ArrowUp),
                i.consume_key(Modifiers::NONE, Key::Enter),
            )
        });
        let n = items.len();
        if n > 0 {
            if down {
                self.index = (self.index + 1) % n;
            }
            if up {
                self.index = (self.index + n - 1) % n;
            }
        }
        self.index = self.index.min(n.saturating_sub(1));
        let mut picked = enter.then(|| items.get(self.index).cloned()).flatten();
        let t = theme::get();
        let resp = egui::Modal::new(egui::Id::new("palette"))
            .frame(crate::ui::modal_frame(ctx).inner_margin(0))
            .show(ctx, |ui| {
                ui.set_width(560.0_f32.min(ctx.screen_rect().width() - 32.0));
                ui.spacing_mut().item_spacing.y = 0.0;
                egui::Frame::new()
                    .inner_margin(egui::Margin::symmetric(16, 0))
                    .show(ui, |ui| {
                        ui.set_height(46.0);
                        ui.horizontal_centered(|ui| {
                            ui.label(
                                RichText::new(egui_phosphor::regular::MAGNIFYING_GLASS)
                                    .color(t.ink_muted),
                            );
                            let edit = ui.add(
                                egui::TextEdit::singleline(&mut self.query)
                                    .frame(false)
                                    .font(egui::FontId::proportional(theme::SIZE_SECTION))
                                    .hint_text("Page, #issue, action…")
                                    .desired_width(ui.available_width() - 56.0),
                            );
                            edit.request_focus();
                            if edit.changed() {
                                self.index = 0;
                            }
                            kbd(ui, "Échap");
                        });
                    });
                ui.painter().hline(
                    ui.max_rect().x_range(),
                    ui.cursor().top(),
                    egui::Stroke::new(1.0, t.line),
                );
                if items.is_empty() {
                    ui.add_space(theme::GAP);
                    ui.horizontal(|ui| {
                        ui.add_space(16.0);
                        crate::ui::muted(ui, "Aucun résultat.");
                    });
                    ui.add_space(theme::GAP);
                }
                egui::ScrollArea::vertical()
                    .max_height(320.0)
                    .show(ui, |ui| {
                        let mut last = None;
                        for (i, it) in items.iter().enumerate() {
                            if last != Some(it.kind) {
                                last = Some(it.kind);
                                let head = match it.kind {
                                    Kind::Page => "PAGES",
                                    Kind::Action => "ACTIONS",
                                    Kind::Ticket => "ISSUES",
                                };
                                ui.add_space(10.0);
                                ui.horizontal(|ui| {
                                    ui.add_space(16.0);
                                    crate::ui::section_label(ui, head);
                                });
                                ui.add_space(4.0);
                            }
                            let selected = i == self.index;
                            let (rect, r) = ui.allocate_exact_size(
                                egui::vec2(ui.available_width() - 12.0, 34.0),
                                egui::Sense::click(),
                            );
                            let rect = rect.translate(egui::vec2(6.0, 0.0));
                            if selected {
                                ui.painter().rect_filled(rect, 7, t.raised);
                            }
                            let fg = if selected { t.ink } else { t.ink_soft };
                            let hint_w = if it.hint.is_empty() {
                                0.0
                            } else {
                                ui.painter()
                                    .layout_no_wrap(
                                        it.hint.clone(),
                                        egui::FontId::monospace(theme::SIZE_LABEL),
                                        t.ink_soft,
                                    )
                                    .size()
                                    .x
                                    + 30.0
                            };
                            let mut job = egui::text::LayoutJob::simple_singleline(
                                it.label.clone(),
                                egui::FontId::proportional(theme::SIZE_BODY),
                                fg,
                            );
                            job.wrap = egui::text::TextWrapping::truncate_at_width(
                                (rect.width() - 20.0 - hint_w).max(0.0),
                            );
                            let lg = ui.painter().layout_job(job);
                            ui.painter().galley(
                                rect.left_center() + egui::vec2(10.0, -lg.size().y / 2.0),
                                lg,
                                fg,
                            );
                            if !it.hint.is_empty() {
                                let g = ui.painter().layout_no_wrap(
                                    it.hint.clone(),
                                    egui::FontId::monospace(theme::SIZE_LABEL),
                                    t.ink_soft,
                                );
                                let chip = egui::Rect::from_center_size(
                                    rect.right_center()
                                        - egui::vec2(10.0 + g.size().x / 2.0 + 5.0, 0.0),
                                    g.size() + egui::vec2(10.0, 2.0),
                                );
                                ui.painter().rect_filled(chip, 4, t.raised);
                                ui.painter()
                                    .galley(chip.center() - g.size() / 2.0, g, t.ink_soft);
                            }
                            if selected && (down || up) {
                                r.scroll_to_me(None);
                            }
                            if r.hovered() && ui.input(|i| i.pointer.delta() != egui::Vec2::ZERO) {
                                self.index = i;
                            }
                            if r.clicked() {
                                picked = Some(it.clone());
                            }
                        }
                        ui.add_space(6.0);
                    });
                ui.painter().hline(
                    ui.max_rect().x_range(),
                    ui.cursor().top(),
                    egui::Stroke::new(1.0, t.line),
                );
                ui.horizontal(|ui| {
                    ui.add_space(16.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(
                                "Haut/Bas naviguer · Entrée ouvrir · Échap fermer · g puis b/i/h… pages",
                            )
                            .size(theme::SIZE_SMALL)
                            .color(t.ink_muted),
                        )
                        .wrap(),
                    );
                });
                ui.add_space(9.0);
            });
        if let Some(it) = picked {
            self.run(cx, it.target, paused);
            return true;
        }
        resp.should_close()
    }

    fn run(&self, cx: &mut Cx, target: Target, paused: bool) {
        match target {
            Target::Page(r) => cx.go(r),
            Target::Ticket(k) => cx.open_issue(&k),
            Target::Action(Action::NewRun) => cx.open_run_dialog(),
            Target::Action(Action::Pane(c)) => cx.pane(c),
            Target::Action(Action::Sync) => cx.post(
                "palette:sync",
                "/tickets/sync?source=github",
                None,
                Some("Synchronisation GitHub demandée."),
            ),
            Target::Action(Action::Dispatcher) if paused => cx.post(
                "palette:dispatcher",
                "/dispatcher/resume",
                None,
                Some("Dispatcher relancé."),
            ),
            Target::Action(Action::Dispatcher) => cx.post(
                "palette:dispatcher",
                "/dispatcher/pause",
                Some(serde_json::json!({ "paused": true })),
                Some("Dispatcher mis en pause."),
            ),
        }
    }
}

fn kbd(ui: &mut egui::Ui, text: &str) {
    let t = theme::get();
    egui::Frame::new()
        .fill(t.raised)
        .corner_radius(4)
        .inner_margin(egui::Margin::symmetric(5, 1))
        .show(ui, |ui| {
            ui.label(
                RichText::new(text)
                    .monospace()
                    .size(theme::SIZE_LABEL)
                    .color(t.ink_soft),
            )
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ticket(n: u64, summary: &str) -> Ticket {
        Ticket {
            key: format!("GH-{n}"),
            summary: summary.into(),
            status: "todo".into(),
            github_number: Some(n),
            ..Default::default()
        }
    }
    fn of(items: &[Item], k: Kind) -> Vec<&Item> {
        items.iter().filter(|i| i.kind == k).collect()
    }

    #[test]
    fn ignores_case_and_accents() {
        assert!(matches("reglages", "Réglages"));
        assert!(matches("BOARD", "Board"));
        assert!(matches("dash air", "#12 Dash en l’air"));
        assert!(!matches("unity", "Budget"));
    }

    #[test]
    fn lists_pages_and_actions_without_query() {
        let items = build_items("", &[ticket(12, "Dash")], false);
        assert_eq!(of(&items, Kind::Page).len(), NAV_ITEMS.len());
        let labels: Vec<_> = of(&items, Kind::Action)
            .iter()
            .map(|i| i.label.as_str())
            .collect();
        assert_eq!(
            labels,
            [
                "Nouveau run…",
                "Synchroniser GitHub",
                "Mettre le dispatcher en pause",
                "Scinder à droite (Ctrl+\\)",
                "Scinder vers le bas (Ctrl+Maj+\\)",
                "Fermer le volet (Ctrl+Maj+W)",
                "Agrandir / restaurer le volet (Ctrl+Maj+M)",
                "Nouvel onglet (Ctrl+Maj+T)",
                "Onglet suivant (Ctrl+PageSuiv)",
                "Onglet précédent (Ctrl+PagePréc)"
            ]
        );
        assert!(of(&items, Kind::Ticket).is_empty());
    }

    #[test]
    fn finds_tickets_by_number_or_words_capped() {
        let ts = [
            ticket(12, "Dash en l’air"),
            ticket(120, "Sprite du héros"),
            ticket(7, "Salle du boss"),
        ];
        let hints = |q| -> Vec<String> {
            build_items(q, &ts, false)
                .into_iter()
                .filter(|i| i.kind == Kind::Ticket)
                .map(|i| i.hint)
                .collect()
        };
        assert_eq!(hints("#12"), ["#12", "#120"]);
        assert_eq!(hints("boss"), ["#7"]);
        assert_eq!(hints("heros"), ["#120"]);
        let many: Vec<_> = (0..MAX_TICKETS as u64 + 5)
            .map(|i| ticket(i, &format!("Carte {i}")))
            .collect();
        assert_eq!(
            of(&build_items("carte", &many, false), Kind::Ticket).len(),
            MAX_TICKETS
        );
    }

    #[test]
    fn offers_resume_when_paused() {
        let l: Vec<_> = build_items("dispatcher", &[], true)
            .into_iter()
            .map(|i| i.label)
            .collect();
        assert_eq!(l, ["Reprendre le dispatcher"]);
    }
}
