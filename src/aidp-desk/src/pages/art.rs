//! Page « Art »: port of `pages/art/**`. Filters (search, statut, issue), paginated grid grouped by
//! issue, lazy pixelated thumbnails, review score pill, run detail by stage, open ticket.
use super::memory::{enc, query_string};
use crate::api::keys;
use crate::api::types::{List, Ticket};
use crate::cx::Cx;
use crate::ui::{self, Tone};
use crate::{format, theme};
use egui::{vec2, RichText, Sense, Ui};
use serde::Deserialize;
use std::collections::HashMap;

pub const PAGE_SIZE: usize = 24;
/// Issue filter value for runs without a ticket (applied on the loaded runs).
const NO_ISSUE: &str = "\u{1}none";
const STATUS_OPTIONS: [(&str, &str); 6] = [
    ("", "Tous les statuts"),
    ("done", "Terminé"),
    ("failed", "Échoué"),
    ("running", "En cours"),
    ("paused", "En pause"),
    ("cancelled", "Annulé"),
];
/// Order of the stages in the comparison: brief, then each pass up to the export.
const STAGE_ORDER: [&str; 9] = [
    "brief", "generate", "animate", "fix", "recheck", "verify", "prepare", "import", "export",
];
const CARD_PIC: f32 = 140.0;
const DETAIL_PIC: f32 = 120.0;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ArtImage {
    pub path: String,
    pub size: u64,
    pub kind: String,
    pub stage: String,
}

/// One art run of `GET /api/art/assets`: finished or not, with its pictures.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ArtRun {
    pub run_id: String,
    pub status: String,
    pub ticket: Option<String>,
    pub started_at: String,
    /// Review mark out of 10, when a review wrote one.
    pub score: Option<f64>,
    pub cover: ArtImage,
    pub images: Vec<ArtImage>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct AssetsPage {
    pub runs: Vec<ArtRun>,
    /// Cursor (`before`) of the next page, None on the last one.
    pub next: Option<String>,
}

pub fn status_label(s: &str) -> &str {
    STATUS_OPTIONS
        .iter()
        .find(|(v, _)| !v.is_empty() && *v == s)
        .map_or(s, |(_, l)| l)
}

fn status_tone(s: &str) -> Tone {
    match s {
        "done" => Tone::Ok,
        "failed" => Tone::Danger,
        "running" => Tone::Warn,
        "paused" | "waiting_gate" => Tone::Warn,
        _ => Tone::Muted,
    }
}

/// Review mark pill: `8.5/10`, green from 8, amber from 5.
pub fn score_pill(score: f64) -> (String, Tone) {
    let tone = if score >= 8.0 {
        Tone::Ok
    } else if score >= 5.0 {
        Tone::Warn
    } else {
        Tone::Danger
    };
    (format!("{}/10", (score * 10.0).round() / 10.0), tone)
}

/// Query of `GET /api/art/assets`; empty filters are left out.
pub fn assets_path(status: &str, issue: &str, q: &str, before: Option<&str>) -> String {
    let limit = PAGE_SIZE.to_string();
    format!(
        "/art/assets{}",
        query_string(&[
            ("limit", &limit),
            ("before", before.unwrap_or("")),
            ("status", status),
            ("issue", issue),
            ("q", q.trim()),
        ])
    )
}

/// `/api/runs/:id/files/<path>` (each segment encoded).
pub fn run_file_path(run_id: &str, path: &str) -> String {
    let p: Vec<String> = path.split('/').map(enc).collect();
    format!("/runs/{}/files/{}", enc(run_id), p.join("/"))
}

pub fn name_of(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn stage_rank(stage: &str) -> usize {
    STAGE_ORDER
        .iter()
        .position(|s| *s == stage)
        .unwrap_or(STAGE_ORDER.len())
}

/// Runs grouped by issue (indices), the group of the newest run first (runs arrive newest first).
pub fn group_by_issue(runs: &[ArtRun]) -> Vec<(String, Vec<usize>)> {
    let mut groups: Vec<(String, Vec<usize>)> = Vec::new();
    for (i, r) in runs.iter().enumerate() {
        let t = r.ticket.clone().unwrap_or_default();
        match groups.iter_mut().find(|(k, _)| *k == t) {
            Some((_, v)) => v.push(i),
            None => groups.push((t, vec![i])),
        }
    }
    groups
}

/// Pictures of a run by stage, stages in pipeline order.
pub fn stages_of(run: &ArtRun) -> Vec<(String, Vec<&ArtImage>)> {
    let mut by: Vec<(String, Vec<&ArtImage>)> = Vec::new();
    for im in &run.images {
        match by.iter_mut().find(|(s, _)| *s == im.stage) {
            Some((_, v)) => v.push(im),
            None => by.push((im.stage.clone(), vec![im])),
        }
    }
    by.sort_by(|(a, _), (b, _)| stage_rank(a).cmp(&stage_rank(b)).then_with(|| a.cmp(b)));
    by
}

fn ticket_label(key: &str) -> String {
    match key.strip_prefix("GH-") {
        Some(n) if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) => format!("#{n}"),
        _ => key.to_string(),
    }
}

#[derive(Default)]
pub struct ArtPage {
    status: String,
    issue: String,
    draft: String,
    q: String,
    /// `before` cursors of the extra pages already requested.
    cursors: Vec<String>,
    selected: Option<String>,
}

impl ArtPage {
    pub fn ui(&mut self, ui: &mut Ui, cx: &mut Cx) {
        ui::page_title(ui, "Art");
        let tq = cx.get::<List<Ticket>>(keys::TICKET_LIST, "/tickets");
        let tickets: Vec<&Ticket> = tq
            .data
            .as_ref()
            .map(|d| {
                d.0.iter()
                    .filter(|t| t.route.as_deref() == Some("art"))
                    .collect()
            })
            .unwrap_or_default();
        let titles: HashMap<&str, &str> = tickets
            .iter()
            .map(|t| (t.key.as_str(), t.summary.as_str()))
            .collect();
        let title_of = |t: &str| -> String {
            if t.is_empty() || t == NO_ISSUE {
                "Sans issue".into()
            } else {
                format!(
                    "{} {}",
                    ticket_label(t),
                    titles.get(t).copied().unwrap_or("")
                )
                .trim()
                .to_string()
            }
        };
        let before = (self.status.clone(), self.issue.clone(), self.q.clone());
        self.filters(ui, &tickets, &title_of);
        if before != (self.status.clone(), self.issue.clone(), self.q.clone()) {
            self.cursors.clear();
        }
        // Server-side issue filter, except the client-side "Sans issue".
        let server_issue = if self.issue == NO_ISSUE {
            ""
        } else {
            &self.issue
        };
        let base = format!(
            "{}/art/{}/{}/{}",
            keys::RUNS,
            self.status,
            server_issue,
            self.q.trim()
        );
        let mut pages: Vec<(String, Option<String>)> = vec![(base.clone(), None)];
        pages.extend(
            self.cursors
                .iter()
                .map(|c| (format!("{base}/{c}"), Some(c.clone()))),
        );
        let mut runs: Vec<ArtRun> = Vec::new();
        let mut next: Option<String> = None;
        let mut first_err = None;
        let mut loading_more = false;
        let mut first_loaded = false;
        for (i, (key, cursor)) in pages.iter().enumerate() {
            let path = assets_path(&self.status, server_issue, &self.q, cursor.as_deref());
            let q = cx.get::<AssetsPage>(key, &path);
            match &q.data {
                Some(p) => {
                    runs.extend(p.runs.iter().cloned());
                    next = p.next.clone();
                    first_loaded |= i == 0;
                }
                None if i == 0 => first_err = Some((q.clone(), key.clone())),
                None => loading_more = true,
            }
        }
        if let Some((q, key)) = first_err.filter(|_| !first_loaded) {
            if ui::query_ui(ui, &q, |_, _| {}) {
                cx.store.retry(&key);
            }
            return;
        }
        if self.issue == NO_ISSUE {
            runs.retain(|r| r.ticket.is_none());
        }
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if runs.is_empty() {
                    ui::muted(ui, "aucun sprite pour ces filtres");
                } else {
                    self.detail(ui, cx, &runs, &title_of);
                    let groups = group_by_issue(&runs);
                    for (ticket, idx) in &groups {
                        ui.add_space(theme::GAP);
                        ui.horizontal_wrapped(|ui| {
                            if ticket.is_empty() {
                                ui.label(
                                    RichText::new("Sans issue").family(crate::theme::bold_family()),
                                );
                            } else if ui
                                .link(
                                    RichText::new(ticket_label(ticket))
                                        .family(crate::theme::bold_family()),
                                )
                                .clicked()
                            {
                                cx.open_issue(ticket);
                            }
                            if let Some(t) = titles.get(ticket.as_str()) {
                                ui.label(RichText::new(*t).color(theme::get().ink_soft));
                            }
                            ui::muted(
                                ui,
                                &format!(
                                    "{} run{}",
                                    idx.len(),
                                    if idx.len() > 1 { "s" } else { "" }
                                ),
                            );
                        });
                        ui.horizontal_wrapped(|ui| {
                            for &i in idx {
                                self.card(ui, cx, &runs[i]);
                            }
                        });
                    }
                }
                if next.is_some() {
                    ui.add_space(theme::GAP);
                    let label = if loading_more {
                        "Chargement…"
                    } else {
                        "Charger plus"
                    };
                    if ui
                        .add_enabled(!loading_more, egui::Button::new(label))
                        .clicked()
                    {
                        self.cursors.extend(next.clone());
                    }
                }
            });
    }

    fn filters(&mut self, ui: &mut Ui, tickets: &[&Ticket], title_of: &dyn Fn(&str) -> String) {
        ui.horizontal_wrapped(|ui| {
            let r = ui::search_field(
                ui,
                &mut self.draft,
                "Rechercher (issue, run, fichier) + Entrée",
                300.0,
            );
            if r.lost_focus() && self.draft.trim() != self.q {
                self.q = self.draft.trim().to_string();
            }
            let status = &mut self.status;
            egui::ComboBox::from_id_salt("art-status")
                .selected_text(
                    STATUS_OPTIONS
                        .iter()
                        .find(|(v, _)| v == status)
                        .map_or("Tous les statuts", |(_, l)| l),
                )
                .show_ui(ui, |ui| {
                    for (v, l) in STATUS_OPTIONS {
                        ui.selectable_value(status, v.to_string(), l);
                    }
                });
            let mut keys: Vec<String> = tickets.iter().map(|t| t.key.clone()).collect();
            if !self.issue.is_empty() && self.issue != NO_ISSUE {
                keys.push(self.issue.clone());
            }
            keys.sort();
            keys.dedup();
            let issue = &mut self.issue;
            egui::ComboBox::from_id_salt("art-issue")
                .width(220.0)
                .selected_text(match issue.as_str() {
                    "" => "Toutes les issues".to_string(),
                    i => title_of(i),
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(issue, String::new(), "Toutes les issues");
                    ui.selectable_value(issue, NO_ISSUE.to_string(), "Sans issue");
                    for k in keys {
                        let l = title_of(&k);
                        ui.selectable_value(issue, k, l);
                    }
                });
        });
    }

    /// One picture: lazily loaded when visible, pixelated, click toggles the detail.
    fn picture(
        &mut self,
        ui: &mut Ui,
        cx: &mut Cx,
        run: &str,
        image: &ArtImage,
        size: f32,
    ) -> bool {
        let t = theme::get();
        let (rect, resp) = ui.allocate_exact_size(vec2(size + 8.0, size + 8.0), Sense::click());
        ui.painter().rect(
            rect,
            theme::RADIUS,
            t.canvas,
            egui::Stroke::new(1.0, t.line),
            egui::StrokeKind::Inside,
        );
        if ui.is_rect_visible(rect) {
            let path = run_file_path(run, &image.path);
            let inner = rect.shrink(4.0);
            match cx.images.get_nearest(&path) {
                Some(tex) => {
                    egui::Image::new((tex.id(), tex.size_vec2()))
                        .fit_to_exact_size(inner.size())
                        .paint_at(ui, inner);
                }
                None => {
                    let txt = if cx.images.failed(&path) {
                        "indisponible"
                    } else {
                        "…"
                    };
                    ui.painter().text(
                        inner.center(),
                        egui::Align2::CENTER_CENTER,
                        txt,
                        egui::TextStyle::Small.resolve(ui.style()),
                        t.ink_faint,
                    );
                }
            }
        }
        resp.on_hover_text(&image.path).clicked()
    }

    fn card(&mut self, ui: &mut Ui, cx: &mut Cx, run: &ArtRun) {
        ui::card(ui, |ui| {
            ui.set_width(CARD_PIC + 8.0);
            if self.picture(ui, cx, &run.run_id, &run.cover, CARD_PIC) {
                self.toggle(&run.run_id);
            }
            ui.horizontal_wrapped(|ui| {
                ui::pill(ui, status_label(&run.status), status_tone(&run.status));
                if let Some(s) = run.score {
                    let (txt, tone) = score_pill(s);
                    ui::pill(ui, &txt, tone).on_hover_text("Note de revue");
                }
            });
            ui.add(
                egui::Label::new(
                    RichText::new(name_of(&run.cover.path))
                        .small()
                        .color(theme::get().ink_muted),
                )
                .truncate(),
            )
            .on_hover_text(&run.cover.path);
            ui.horizontal_wrapped(|ui| {
                let open = self.selected.as_deref() == Some(run.run_id.as_str());
                if ui
                    .selectable_label(open, format!("Détail ({})", run.images.len()))
                    .clicked()
                {
                    self.toggle(&run.run_id);
                }
                if let Some(t) = &run.ticket {
                    if ui.link("Issue").clicked() {
                        cx.open_issue(t);
                    }
                }
            });
        });
    }

    fn toggle(&mut self, id: &str) {
        self.selected = if self.selected.as_deref() == Some(id) {
            None
        } else {
            Some(id.to_string())
        };
    }

    /// Every picture of the selected run, stage by stage.
    fn detail(
        &mut self,
        ui: &mut Ui,
        cx: &mut Cx,
        runs: &[ArtRun],
        title_of: &dyn Fn(&str) -> String,
    ) {
        let Some(run) = self
            .selected
            .as_ref()
            .and_then(|id| runs.iter().find(|r| &r.run_id == id))
        else {
            return;
        };
        let t = theme::get();
        let mut close = false;
        let mut open_issue = None;
        ui::card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    egui::Label::new(
                        RichText::new(title_of(run.ticket.as_deref().unwrap_or("")))
                            .family(crate::theme::bold_family()),
                    )
                    .wrap(),
                );
                ui::muted(
                    ui,
                    &format!(
                        "run {} · {}",
                        run.run_id,
                        format::datetime_iso(Some(&run.started_at))
                    ),
                );
                ui::pill(ui, status_label(&run.status), status_tone(&run.status));
                if let Some(s) = run.score {
                    let (txt, tone) = score_pill(s);
                    ui::pill(ui, &txt, tone);
                }
                if let Some(k) = &run.ticket {
                    if ui.link("Ouvrir l'issue").clicked() {
                        open_issue = Some(k.clone());
                    }
                }
                if ui.small_button("Fermer").clicked() {
                    close = true;
                }
            });
            for (stage, images) in stages_of(run) {
                ui.add_space(4.0);
                ui.label(
                    RichText::new(if stage.is_empty() {
                        "racine".into()
                    } else {
                        stage.to_uppercase()
                    })
                    .small()
                    .color(t.ink_faint),
                );
                ui.horizontal_wrapped(|ui| {
                    for im in images {
                        ui.vertical(|ui| {
                            ui.set_width(DETAIL_PIC + 8.0);
                            self.picture(ui, cx, &run.run_id, im, DETAIL_PIC);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(format!(
                                        "{} · {}",
                                        name_of(&im.path),
                                        format::bytes(im.size)
                                    ))
                                    .small()
                                    .color(t.ink_muted),
                                )
                                .truncate(),
                            )
                            .on_hover_text(&im.path);
                        });
                    }
                });
            }
        });
        if let Some(k) = open_issue {
            cx.open_issue(&k);
        }
        if close {
            self.selected = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn img(path: &str, stage: &str) -> ArtImage {
        ArtImage {
            path: path.into(),
            size: 2048,
            kind: "png".into(),
            stage: stage.into(),
        }
    }

    fn run(id: &str, ticket: Option<&str>, status: &str) -> ArtRun {
        ArtRun {
            run_id: id.into(),
            status: status.into(),
            ticket: ticket.map(Into::into),
            cover: img("export/final.png", "export"),
            images: vec![
                img("export/final.png", "export"),
                img("generate/raw.png", "generate"),
                img("fix/fixed.png", "fix"),
            ],
            ..Default::default()
        }
    }

    #[test]
    fn query_string_without_empty_filters() {
        assert_eq!(assets_path("", "", " ", None), "/art/assets?limit=24");
        assert_eq!(
            assets_path("done", "GH-7", "hero", Some("c1")),
            "/art/assets?limit=24&before=c1&status=done&issue=GH-7&q=hero"
        );
    }

    #[test]
    fn groups_by_issue_in_order() {
        let runs = [
            run("a", Some("GH-7"), "done"),
            run("b", None, "done"),
            run("c", Some("GH-7"), "failed"),
        ];
        assert_eq!(
            group_by_issue(&runs),
            vec![("GH-7".to_string(), vec![0, 2]), (String::new(), vec![1])]
        );
    }

    #[test]
    fn stages_follow_the_pipeline() {
        let r = run("a", None, "done");
        let order: Vec<_> = stages_of(&r).into_iter().map(|(s, _)| s).collect();
        assert_eq!(order, ["generate", "fix", "export"]);
    }

    #[test]
    fn score_and_labels() {
        assert_eq!(score_pill(8.5), ("8.5/10".to_string(), Tone::Ok));
        assert_eq!(score_pill(5.0).1, Tone::Warn);
        assert_eq!(score_pill(4.24).0, "4.2/10");
        assert_eq!(score_pill(4.0).1, Tone::Danger);
        assert_eq!(status_label("done"), "Terminé");
        assert_eq!(status_label("waiting_gate"), "waiting_gate");
        assert_eq!(
            run_file_path("run-1", "export/mon sprite.png"),
            "/runs/run-1/files/export/mon%20sprite.png"
        );
        assert_eq!(name_of("a/b/c.png"), "c.png");
    }

    #[test]
    fn page_parses() {
        let p: AssetsPage = serde_json::from_value(serde_json::json!({
            "runs":[{"runId":"r","status":"done","ticket":"GH-7","startedAt":"x","score":8.5,
              "cover":{"path":"a.png","size":1,"kind":"png","stage":"export"},"images":[]}],
            "next":"cur"
        }))
        .unwrap();
        assert_eq!(p.next.as_deref(), Some("cur"));
        assert_eq!(p.runs[0].score, Some(8.5));
    }
}
