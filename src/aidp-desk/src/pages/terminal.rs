//! Page « Terminal » (stub). The embedded terminal (`egui_term`) lands here; no shared file needs editing.
use crate::cx::Cx;
use crate::ui;

#[derive(Default)]
pub struct TerminalPage;

impl TerminalPage {
    pub fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut Cx) {
        ui::page_title(ui, "Terminal");
        ui::muted(ui, "Terminal intégré : bientôt disponible.");
    }
}
