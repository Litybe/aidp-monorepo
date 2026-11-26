//! Cost: pure helpers (header label, run / stage sums) and the « Coûts » tab.
use super::util::{hbar, plural};
use crate::api::types::issue::{CostAmount, IssueCost, TicketCostSummary};
use crate::api::types::RunStage;
use crate::cx::Cx;
use crate::format::{datetime_iso, int, tokens, usd};
use crate::theme;
use crate::ui;
use egui::{RichText, Ui};

/// Header label of a ticket's cost: `1,20 $US · 12,3 k tok`, tokens alone, or empty.
pub fn cost_label(c: Option<&TicketCostSummary>) -> String {
    let Some(c) = c else {
        return String::new();
    };
    let t = c
        .totals
        .as_ref()
        .and_then(|t| t.total_tokens)
        .or(c.total_tokens)
        .or(c.tokens)
        .filter(|t| *t > 0.0);
    match (c.cost_usd.filter(|u| *u > 0.0), t) {
        (Some(u), Some(t)) => format!("{} · {}", usd(u), tokens(t)),
        (Some(u), None) => usd(u),
        (None, Some(t)) => tokens(t),
        _ => String::new(),
    }
}

/// Stages that need no further work, over every stage of the run: (settled, total).
pub fn stage_progress(stages: &[RunStage]) -> (usize, usize) {
    (
        stages
            .iter()
            .filter(|s| s.status == "done" || s.status == "skipped")
            .count(),
        stages.len(),
    )
}

/// Sum of the stage costs, `None` when no stage carries one.
pub fn run_cost(stages: &[RunStage]) -> Option<f64> {
    let costs: Vec<f64> = stages.iter().filter_map(|s| s.cost_usd).collect();
    (!costs.is_empty()).then(|| costs.iter().sum())
}

/// The cost detail has nothing to show.
pub fn is_empty(c: &IssueCost) -> bool {
    c.runs.is_empty() && c.session_count == 0
}

fn counters(ui: &mut Ui, a: &CostAmount) {
    for v in [a.input, a.output, a.cache_read, a.cache_create] {
        ui.label(int(v as i64));
    }
    ui.label(RichText::new(usd(a.cost_usd)).family(crate::theme::bold_family()));
}

fn head(ui: &mut Ui, first: &str) {
    for h in [first, "Entrée", "Sortie", "Cache lu", "Cache écrit", "Coût"] {
        ui.label(RichText::new(h).small().color(theme::get().ink_faint));
    }
    ui.end_row();
}

fn group_table(
    ui: &mut Ui,
    title: &str,
    first: &str,
    rows: &[crate::api::types::issue::CostGroup],
) {
    if rows.is_empty() {
        return;
    }
    ui.label(
        RichText::new(title)
            .small()
            .family(crate::theme::bold_family()),
    );
    egui::ScrollArea::horizontal()
        .scroll_bar_visibility(hbar(ui))
        .id_salt(("cost-scroll", title))
        .show(ui, |ui| {
            egui::Grid::new(("cost", title))
                .striped(true)
                .show(ui, |ui| {
                    head(ui, first);
                    for r in rows {
                        ui.label(RichText::new(&r.key).monospace());
                        counters(ui, &r.amount);
                        ui.end_row();
                    }
                });
        });
}

/// « Coûts » tab: tokens and dollars in total, per run, per stage and per agent, plus Pixellab credits.
pub fn cost_tab(ui: &mut Ui, cx: &mut Cx, key: &str) {
    let path = format!("/tickets/{}/cost/detail", super::util::enc(key));
    let q = cx.get::<IssueCost>(&format!("tickets/cost/{key}/detail"), &path);
    let Some(c) = q.data.as_ref() else {
        if q.state == crate::store::State::Loading {
            ui::muted(ui, "Chargement…");
        }
        return;
    };
    ui::card(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            crate::ui::section_title(ui, "Coût");
            if !is_empty(c) {
                ui::muted(
                    ui,
                    &format!(
                        "{} · {} tokens",
                        usd(c.totals.cost_usd),
                        int(c.totals.total_tokens as i64)
                    ),
                );
            }
        });
        if is_empty(c) {
            ui::muted(ui, "Aucun coût enregistré pour cette issue.");
            return;
        }
        egui::ScrollArea::horizontal()
            .scroll_bar_visibility(hbar(ui))
            .id_salt("cost-total-scroll")
            .show(ui, |ui| {
                egui::Grid::new("cost-total").striped(true).show(ui, |ui| {
                    head(ui, "Total des runs");
                    ui.label(format!("{} run{}", c.runs.len(), plural(c.runs.len())));
                    counters(ui, &c.totals);
                    ui.end_row();
                });
            });
        if let Some(p) = &c.pixellab {
            let credits = p
                .credits
                .map_or(String::new(), |n| format!(" · {} crédits", int(n as i64)));
            ui::muted(
                ui,
                &format!(
                    "Pixellab : {} génération{}{credits}",
                    p.generations,
                    plural(p.generations as usize)
                ),
            );
        }
        if !c.runs.is_empty() {
            ui.label(
                RichText::new("Par run")
                    .small()
                    .family(crate::theme::bold_family()),
            );
            for r in &c.runs {
                let title = format!(
                    "{}  {}  {}  {} tok  {}",
                    r.pipeline_id,
                    r.run_id,
                    datetime_iso(r.started_at.as_deref()),
                    int(r.amount.total_tokens as i64),
                    usd(r.amount.cost_usd)
                );
                egui::CollapsingHeader::new(title)
                    .id_salt(("cost-run", &r.run_id))
                    .show(ui, |ui| {
                        if let Some(p) = &r.pixellab {
                            let spent = p
                                .spent
                                .map_or(String::new(), |n| format!(" · {} crédits", int(n as i64)));
                            ui::pill(
                                ui,
                                &format!("Pixellab {} gén.{spent}", p.generations),
                                ui::Tone::Human,
                            );
                        }
                        if r.stages.is_empty() {
                            ui::muted(ui, "Aucun usage enregistré pour ce run.");
                            return;
                        }
                        egui::ScrollArea::horizontal()
                            .scroll_bar_visibility(hbar(ui))
                            .id_salt(("cost-stages-scroll", &r.run_id))
                            .show(ui, |ui| {
                                egui::Grid::new(("cost-stages", &r.run_id))
                                    .striped(true)
                                    .show(ui, |ui| {
                                        head(ui, "Étape (agent)");
                                        for s in &r.stages {
                                            let agent = s
                                                .agent
                                                .as_deref()
                                                .map_or(String::new(), |a| format!(" ({a})"));
                                            ui.label(
                                                RichText::new(format!("{}{agent}", s.stage))
                                                    .monospace(),
                                            );
                                            counters(ui, &s.amount);
                                            ui.end_row();
                                        }
                                    });
                            });
                    });
            }
        }
        group_table(ui, "Par étape", "Étape", &c.by_stage);
        group_table(ui, "Par agent", "Agent", &c.by_agent);
        if c.session_count > 0 {
            ui::muted(
                ui,
                &format!(
                    "Sessions de l'issue (transcripts, hors découpage par run) : {} · {} tokens · {}",
                    c.session_count,
                    int(c.sessions.total_tokens as i64),
                    usd(c.sessions.cost_usd)
                ),
            );
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::types::issue::CostTotalsLoose;

    fn stage(status: &str, cost: Option<f64>) -> RunStage {
        RunStage {
            status: status.into(),
            cost_usd: cost,
            ..Default::default()
        }
    }

    #[test]
    fn header_label() {
        assert_eq!(cost_label(None), "");
        let mut c = TicketCostSummary {
            cost_usd: Some(1.2),
            tokens: Some(12_300.0),
            ..Default::default()
        };
        assert_eq!(
            cost_label(Some(&c)),
            format!("{} · {}", usd(1.2), tokens(12_300.0))
        );
        c.totals = Some(CostTotalsLoose {
            total_tokens: Some(1_000_000.0),
        });
        assert!(cost_label(Some(&c)).ends_with(&tokens(1_000_000.0)));
        c.cost_usd = Some(0.0);
        assert_eq!(cost_label(Some(&c)), tokens(1_000_000.0));
        c.totals = None;
        c.tokens = Some(0.0);
        assert_eq!(cost_label(Some(&c)), "");
    }

    #[test]
    fn run_sums() {
        let s = [
            stage("done", Some(1.5)),
            stage("skipped", None),
            stage("running", Some(0.5)),
        ];
        assert_eq!(stage_progress(&s), (2, 3));
        assert_eq!(run_cost(&s), Some(2.0));
        assert_eq!(run_cost(&[stage("done", None)]), None);
    }

    #[test]
    fn cost_detail_parses_flattened_amounts() {
        let c: IssueCost = serde_json::from_str(
            r#"{"totals":{"input":1000,"output":2,"cacheRead":3,"cacheCreate":4,"totalTokens":1009,"costUsd":3.5},
                "runs":[{"runId":"run-a","pipelineId":"dev-unity","input":1000,"costUsd":3.5,
                  "stages":[{"stage":"implement","agent":"executor","input":600,"costUsd":2}],
                  "pixellab":{"generations":4,"spent":12}}],
                "byStage":[{"key":"implement","count":1,"input":600,"costUsd":2}],
                "sessionCount":2,"pixellab":{"generations":4,"credits":12}}"#,
        )
        .unwrap();
        assert_eq!(c.totals.total_tokens, 1009.0);
        assert_eq!(c.runs[0].stages[0].amount.cost_usd, 2.0);
        assert_eq!(c.by_stage[0].amount.input, 600.0);
        assert!(!is_empty(&c));
        assert!(is_empty(&IssueCost::default()));
    }
}
