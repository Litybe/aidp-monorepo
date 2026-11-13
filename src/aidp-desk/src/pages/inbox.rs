//! Page « Inbox » (stub). Own this file; no shared file needs editing.
use crate::api::{
    keys,
    types::{InboxEntry, List},
};
use crate::cx::Cx;
use crate::ui;

#[derive(Default)]
pub struct InboxPage;

impl InboxPage {
    pub fn ui(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        ui::page_title(ui, "Inbox");
        cx.view::<List<InboxEntry>>(ui, keys::INBOX, "/inbox", |ui, items| {
            if items.0.is_empty() {
                ui::muted(ui, "Rien à traiter.");
            }
            ui::virtual_list(ui, 24.0, items.0.len(), |ui, i| {
                let e = &items.0[i];
                ui.horizontal(|ui| {
                    ui::pill(ui, &e.kind, ui::Tone::Accent);
                    ui.label(&e.title);
                });
            });
        });
    }
}
