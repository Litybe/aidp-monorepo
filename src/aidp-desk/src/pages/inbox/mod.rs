//! Page « Inbox » (port of `aidp-studio/src/pages/inbox`).
pub mod groups;
pub mod items;

use crate::api::{
    keys,
    types::{InboxEntry, List, Ticket},
};
use crate::cx::Cx;
use crate::theme;
use crate::ui;
use groups::{group_inbox, GROUPS};
use items::{draw_row, group_rows, Drafts};

#[derive(Default)]
pub struct InboxPage {
    drafts: Drafts,
}

impl InboxPage {
    pub fn ui(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        ui::page_title(ui, "Inbox");
        let inbox = cx.get::<List<InboxEntry>>(keys::INBOX, "/inbox");
        let tickets = cx.get::<List<Ticket>>(keys::TICKET_LIST, "/tickets");
        if ui::query_ui(ui, &inbox, |_, _| {}) {
            cx.store.retry(keys::INBOX);
        }
        let Some(entries) = inbox.data.as_deref() else {
            return;
        };
        let none = List::default();
        let list = tickets.data.as_deref().unwrap_or(&none);
        let groups = group_inbox(&entries.0, &list.0);
        let total = groups.total();
        let c = theme::get();
        ui.label(
            egui::RichText::new(match total {
                0 => "Tout ce qui attend une décision apparaît ici.".to_string(),
                1 => "1 élément attend une décision.".to_string(),
                n => format!("{n} éléments attendent une décision."),
            })
            .color(c.ink_muted),
        );
        ui.add_space(theme::GAP);
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if total == 0 {
                    ui::card(ui, |ui| {
                        ui.label("Rien n'attend de décision.");
                        ui::muted(
                            ui,
                            "Les merges, questions de session et issues bloquées arriveront ici.",
                        );
                    });
                }
                for g in &GROUPS {
                    let n = groups.len_of(g.id);
                    if n == 0 {
                        continue;
                    }
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(g.title).family(crate::theme::bold_family()));
                        ui::pill(ui, &n.to_string(), ui::Tone::Muted);
                    });
                    for row in group_rows(&groups, g.id) {
                        draw_row(ui, cx, &mut self.drafts, &row);
                    }
                    ui.add_space(theme::GAP);
                }
            });
    }
}
