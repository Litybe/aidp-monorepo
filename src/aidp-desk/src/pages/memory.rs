//! Page « Mémoire » (stub). Own this file; no shared file needs editing.
use crate::api::{keys, types::List};
use crate::cx::Cx;
use crate::ui;

#[derive(Default)]
pub struct MemoryPage;

impl MemoryPage {
    pub fn ui(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        ui::page_title(ui, "Mémoire");
        cx.view::<List<serde_json::Value>>(ui, keys::MEMORY, "/memory", |ui, items| {
            ui.label(format!("{} entrées de mémoire", items.0.len()));
        });
    }
}
