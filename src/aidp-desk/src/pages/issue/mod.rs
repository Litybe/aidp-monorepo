//! Route `Issue(key)` (stub: ticket detail + Markdown body). Split into more files in this folder.
use crate::api::{keys, types::TicketDetail};
use crate::cx::Cx;
use crate::ui;
use egui_commonmark::{CommonMarkCache, CommonMarkViewer};

#[derive(Default)]
pub struct IssuePage {
    markdown: CommonMarkCache,
}

impl IssuePage {
    pub fn ui(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        let Some(key) = cx.nav.issue_key().map(str::to_string) else {
            return;
        };
        if ui.button("← Retour").clicked() {
            cx.back();
        }
        ui::page_title(ui, &key);
        let (k, path) = (keys::ticket(&key), format!("/tickets/{key}"));
        let md = &mut self.markdown;
        cx.view::<TicketDetail>(ui, &k, &path, |ui, d| {
            ui.horizontal(|ui| {
                ui::pill(ui, &d.ticket.status, ui::Tone::of_status(&d.ticket.status));
                ui.label(&d.ticket.summary);
            });
            ui.separator();
            egui::ScrollArea::vertical()
                .show(ui, |ui| CommonMarkViewer::new().show(ui, md, &d.body));
        });
    }
}
