//! Page « Réglages » (stub). Own this file; no shared file needs editing.
use crate::api::{keys, types::GatewayStatus};
use crate::cx::Cx;
use crate::ui;

#[derive(Default)]
pub struct SettingsPage;

impl SettingsPage {
    pub fn ui(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        ui::page_title(ui, "Réglages");
        ui.label(format!("Daemon : {}", cx.client.base()));
        ui.label(if cx.client.has_token() {
            "Jeton : défini"
        } else {
            "Jeton : aucun"
        });
        cx.view::<GatewayStatus>(ui, keys::GATEWAY_STATUS, "/gateway/status", |ui, s| {
            ui.label(format!("Dossier d'état : {}", s.state_dir));
        });
        if ui.button("Tout rafraîchir").clicked() {
            cx.store.invalidate_all();
        }
    }
}
