//! Page « Accueil » (stub: title + one store fetch). Own this file; no shared file needs editing.
use crate::api::{keys, types::GatewayStatus};
use crate::cx::Cx;
use crate::{format, ui};

#[derive(Default)]
pub struct HomePage;

impl HomePage {
    pub fn ui(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        ui::page_title(ui, "Accueil");
        cx.view::<GatewayStatus>(ui, keys::GATEWAY_STATUS, "/gateway/status", |ui, s| {
            ui::card(ui, |ui| {
                ui.label(format!(
                    "Sessions : {} en cours, {} en file, {} au total",
                    s.sessions.running, s.sessions.queued, s.sessions.total
                ));
                ui.label(format!(
                    "Automations : {}/{} actives",
                    s.automations.enabled, s.automations.total
                ));
                ui.label(format!(
                    "Uptime : {}",
                    format::duration(s.uptime_sec * 1000.0)
                ));
            });
        });
    }
}
