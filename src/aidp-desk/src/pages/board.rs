//! Page « Board » (stub: ticket keys from the store). Own this file; no shared file needs editing.
use crate::api::{
    keys,
    types::{List, Ticket},
};
use crate::cx::Cx;
use crate::ui;

#[derive(Default)]
pub struct BoardPage;

impl BoardPage {
    pub fn ui(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        ui::page_title(ui, "Board");
        let q = cx.get::<List<Ticket>>(keys::TICKET_LIST, "/tickets");
        let mut open = None;
        if ui::query_ui(ui, &q, |ui, tickets| {
            ui::virtual_list(ui, 24.0, tickets.0.len(), |ui, i| {
                let t = &tickets.0[i];
                ui.horizontal(|ui| {
                    if ui.link(&t.key).clicked() {
                        open = Some(t.key.clone());
                    }
                    ui::pill(ui, &t.status, ui::Tone::of_status(&t.status));
                    ui.label(&t.summary);
                });
            });
        }) {
            cx.store.retry(keys::TICKET_LIST);
        }
        if let Some(k) = open {
            cx.open_issue(&k);
        }
    }
}
