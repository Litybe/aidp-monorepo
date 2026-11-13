//! Page « Unity » (stub). Own this file; no shared file needs editing.
use crate::api::keys;
use crate::cx::Cx;
use crate::{realtime::clip, ui};

#[derive(Default)]
pub struct UnityPage;

impl UnityPage {
    pub fn ui(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        ui::page_title(ui, "Unity");
        cx.view::<serde_json::Value>(ui, keys::UNITY_STATUS, "/unity/status", |ui, v| {
            ui::card(ui, |ui| ui.monospace(clip(&v.to_string())));
        });
    }
}
