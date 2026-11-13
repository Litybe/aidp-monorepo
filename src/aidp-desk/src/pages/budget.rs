//! Page « Budget » (stub). Own this file; no shared file needs editing.
use crate::api::{keys, types::DispatcherBudget};
use crate::cx::Cx;
use crate::{format, ui};

#[derive(Default)]
pub struct BudgetPage;

impl BudgetPage {
    pub fn ui(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        ui::page_title(ui, "Budget");
        cx.view::<DispatcherBudget>(
            ui,
            keys::DISPATCHER_BUDGET,
            "/dispatcher/budget",
            |ui, b| {
                ui::card(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Verdict :");
                        let v = if b.verdict.verdict.is_empty() {
                            "—"
                        } else {
                            &b.verdict.verdict
                        };
                        ui::pill(ui, v, ui::Tone::of_status(v));
                    });
                    ui.label(format!(
                        "5 h : {} % · 7 j : {} %",
                        format::number(b.verdict.utilization5h * 100.0, 1),
                        format::number(b.verdict.utilization7d * 100.0, 1)
                    ));
                    ui.label(&b.verdict.why);
                });
            },
        );
    }
}
