//! Page « Art » (stub). Own this file; no shared file needs editing.
use crate::api::{
    keys,
    types::{List, Ticket},
};
use crate::cx::Cx;
use crate::ui;

#[derive(Default)]
pub struct ArtPage;

impl ArtPage {
    pub fn ui(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        ui::page_title(ui, "Art");
        cx.view::<List<Ticket>>(ui, keys::TICKET_LIST, "/tickets", |ui, tickets| {
            let n = tickets
                .0
                .iter()
                .filter(|t| t.route.as_deref() == Some("art"))
                .count();
            ui.label(format!("{n} tickets art"));
        });
    }
}
