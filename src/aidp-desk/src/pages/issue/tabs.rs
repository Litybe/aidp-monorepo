//! « Artefacts », « Preuves », « Hypothèses » and « Journal » tabs, and the run file listing they share.
use super::util::{enc, enc_path, markdown};
use crate::api::types::issue::{IssueRun, Journal, JournalLine};
use crate::api::types::{List, RunFile};
use crate::cx::Cx;
use crate::format::bytes;
use crate::store::State;
use crate::theme;
use crate::ui;
use egui::{RichText, Ui};
use egui_commonmark::CommonMarkCache;
use serde_json::Value;
use std::collections::HashSet;

/// The journal keeps the last lines only (bounded view; the file stays on the daemon).
pub const JOURNAL_MAX: usize = 300;

#[derive(Default)]
pub struct TabsState {
    /// Artefacts opened by hand, by `run/path`.
    pub open: HashSet<String>,
}

/// Files of every run of the ticket, tagged with their run. A run without the route yields nothing.
pub struct RunFiles {
    pub files: Vec<(String, RunFile)>,
    /// Every run answered 404 / 405: the daemon has no such route.
    pub missing: bool,
    pub pending: bool,
}

pub fn run_files_path(run: &str, path: &str) -> String {
    format!("/runs/{}/files/{}", enc(run), enc_path(path))
}

pub fn all_run_files(cx: &mut Cx, run_ids: &[String]) -> RunFiles {
    let mut out = RunFiles {
        files: vec![],
        missing: !run_ids.is_empty(),
        pending: false,
    };
    for id in run_ids {
        let q = cx.get::<List<RunFile>>(
            &format!("runs/files/{id}/i"),
            &format!("/runs/{}/files", enc(id)),
        );
        out.pending |= q.data.is_none() && q.state == State::Loading;
        out.missing &=
            q.state == State::Error && q.error.as_ref().is_some_and(|e| e.is_not_found());
        if let Some(l) = q.data {
            out.files
                .extend(l.0.iter().map(|f| (id.clone(), f.clone())));
        }
    }
    out
}

fn soon(ui: &mut Ui, what: &str) {
    ui::muted(ui, &format!("{what} : bientôt disponible."));
}

fn none_linked(ui: &mut Ui) {
    ui::muted(ui, "Aucun run lié pour l'instant.");
}

pub fn artifacts_tab(
    ui: &mut Ui,
    cx: &mut Cx,
    st: &mut TabsState,
    md: &mut CommonMarkCache,
    run_ids: &[String],
) {
    if run_ids.is_empty() {
        return none_linked(ui);
    }
    let rf = all_run_files(cx, run_ids);
    if rf.missing {
        return soon(ui, "Artefacts");
    }
    let docs: Vec<_> = rf.files.iter().filter(|f| f.1.kind == "md").collect();
    if rf.pending && docs.is_empty() {
        return ui::muted(ui, "Chargement…");
    }
    if docs.is_empty() {
        return ui::muted(ui, "Aucun artefact Markdown.");
    }
    let t = theme::get();
    for (run, f) in docs {
        let key = format!("{run}/{}", f.path);
        let open = st.open.contains(&key);
        ui::card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let stage = f
                    .stage
                    .as_deref()
                    .map_or(String::new(), |s| format!("{s}  "));
                let title = format!("{} {stage}{}", if open { "v" } else { ">" }, f.path);
                if ui
                    .add(egui::Button::new(&title).frame(false).truncate())
                    .on_hover_text(&f.path)
                    .clicked()
                {
                    if open {
                        st.open.remove(&key);
                    } else {
                        st.open.insert(key.clone());
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(bytes(f.size)).small().color(t.ink_faint));
                });
            });
            if open {
                ui.separator();
                let path = run_files_path(run, &f.path);
                let q = cx
                    .store
                    .get_with::<String>(&format!("runs/file/{run}/{}", f.path), {
                        let p = path.clone();
                        move |c| c.get_text(&p)
                    });
                match (&q.data, &q.error) {
                    (Some(text), _) => markdown(ui, md, text),
                    (None, Some(e)) => {
                        ui.colored_label(ui::Tone::Danger.color(), e.to_string());
                    }
                    _ => ui::muted(ui, "Chargement…"),
                }
            }
        });
    }
}

pub fn proofs_tab(ui: &mut Ui, cx: &mut Cx, run_ids: &[String]) {
    if run_ids.is_empty() {
        return none_linked(ui);
    }
    let rf = all_run_files(cx, run_ids);
    if rf.missing {
        return soon(ui, "Preuves");
    }
    let images: Vec<_> = rf
        .files
        .iter()
        .filter(|f| f.1.kind == "png" || f.1.kind == "gif")
        .collect();
    if images.is_empty() {
        return ui::muted(ui, "Aucune capture ni GIF.");
    }
    let t = theme::get();
    // card = 224 content + frame margins (both sides) + 2 stroke
    let sp = ui.spacing().item_spacing.x;
    let card_w = 224.0 + 2.0 * theme::CARD_PAD as f32 + 2.0;
    let cols = (((ui.available_width() + sp) / (card_w + sp)).floor() as usize).max(1);
    for row in images.chunks(cols) {
        ui.horizontal_top(|ui| {
            for (run, f) in row {
                ui::card(ui, |ui| {
                    ui.set_width(224.0);
                    let path = run_files_path(run, &f.path);
                    match cx.images.get(&path) {
                        Some(tex) => {
                            ui.add(
                                egui::Image::from_texture(egui::load::SizedTexture::from_handle(
                                    &tex,
                                ))
                                .max_size(egui::vec2(224.0, 192.0))
                                .maintain_aspect_ratio(true),
                            );
                        }
                        None if cx.images.failed(&path) => ui::muted(ui, "Image illisible."),
                        None => ui::muted(ui, "Chargement…"),
                    }
                    ui.add(
                        egui::Label::new(
                            RichText::new(format!("{} · {}", f.path, bytes(f.size)))
                                .small()
                                .color(t.ink_faint),
                        )
                        .truncate(),
                    )
                    .on_hover_text(&f.path);
                });
            }
        });
    }
}

fn assumption_text(v: &Value, keys: &[&str]) -> Option<String> {
    keys.iter()
        .find_map(|k| v.get(k).filter(|x| !x.is_null()))
        .map(|x| match x {
            Value::String(s) => s.clone(),
            x => x.to_string(),
        })
        .filter(|s| !s.is_empty())
}

pub fn assumptions_tab(ui: &mut Ui, cx: &mut Cx, run_ids: &[String]) {
    let Some(last) = run_ids.last() else {
        return none_linked(ui);
    };
    let q = cx.get::<IssueRun>(
        &format!("runs/detail/{last}/i"),
        &format!("/runs/{}", enc(last)),
    );
    if q.data.is_none() && q.error.as_ref().is_some_and(|e| e.is_not_found()) {
        return soon(ui, "Hypothèses");
    }
    let list = q
        .data
        .as_ref()
        .map(|r| r.assumptions.as_slice())
        .unwrap_or(&[]);
    if list.is_empty() {
        return ui::muted(ui, "Aucune décision prise sans demander.");
    }
    let t = theme::get();
    for a in list {
        ui::card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(assumption_text(a, &["choice"]).unwrap_or_default());
            if let Some(r) = assumption_text(a, &["reason"]) {
                ui.label(RichText::new(format!("Raison : {r}")).color(t.ink_muted));
            }
            if let Some(r) = assumption_text(
                a,
                &["rejected", "rejected_alternative", "rejectedAlternative"],
            ) {
                ui.label(RichText::new(format!("Écarté : {r}")).color(t.ink_faint));
            }
            let auto = ["auto_answered", "autoAnswered"]
                .iter()
                .any(|k| a.get(k) == Some(&Value::Bool(true)));
            if auto {
                ui.label(
                    RichText::new("répondu automatiquement")
                        .small()
                        .color(t.running),
                );
            }
        });
    }
}

fn journal_line(l: &JournalLine) -> String {
    let to =
        l.to.as_deref()
            .filter(|s| !s.is_empty())
            .map_or(String::new(), |t| format!(" → {t}"));
    let reason = l
        .reason
        .as_deref()
        .filter(|s| !s.is_empty())
        .map_or(String::new(), |r| format!(" ({r})"));
    let actor = l
        .actor
        .as_deref()
        .filter(|s| !s.is_empty())
        .map_or(String::new(), |a| format!(" · {a}"));
    format!(
        "{} {} {}{to}{reason}{actor}",
        l.time.as_deref().unwrap_or(""),
        l.step.as_deref().unwrap_or(""),
        l.from.as_deref().unwrap_or("")
    )
    .replace('\n', " ")
}

/// The last `JOURNAL_MAX` lines (bounded view).
pub fn last_lines(lines: &[JournalLine]) -> &[JournalLine] {
    &lines[lines.len().saturating_sub(JOURNAL_MAX)..]
}

/// Visible height of the journal list; the rest scrolls.
const JOURNAL_VIEW_H: f32 = 480.0;

pub fn journal_tab(ui: &mut Ui, cx: &mut Cx, flow_key: &str) {
    let q = cx.get::<Journal>(
        &format!("flow/{flow_key}/journal"),
        &format!("/flows/{}/journal", enc(flow_key)),
    );
    let Some(j) = &q.data else {
        match &q.error {
            Some(e) if e.is_not_found() => soon(ui, "Journal"),
            Some(e) => {
                ui.colored_label(ui::Tone::Danger.color(), e.to_string());
            }
            None => ui::muted(ui, "Chargement…"),
        }
        return;
    };
    let lines = last_lines(&j.0);
    if lines.is_empty() {
        return ui::muted(ui, "Journal vide.");
    }
    let row_h = ui.text_style_height(&egui::TextStyle::Small);
    // Stable horizontal extent: longest line (list bounded to JOURNAL_MAX, recomputed each frame).
    let mut mono = egui::TextStyle::Monospace.resolve(ui.style());
    mono.size = egui::TextStyle::Small.resolve(ui.style()).size;
    let glyph_w = ui.fonts(|f| f.glyph_width(&mono, 'M'));
    let longest = lines
        .iter()
        .map(|l| journal_line(l).chars().count())
        .max()
        .unwrap_or(0);
    egui::ScrollArea::both()
        .id_salt("journal-scroll")
        .max_height(JOURNAL_VIEW_H)
        .auto_shrink([false, true])
        .stick_to_bottom(true)
        .show_rows(ui, row_h, lines.len(), |ui, range| {
            ui.set_min_width(longest as f32 * glyph_w);
            for l in &lines[range] {
                let text = journal_line(l);
                ui.add(
                    egui::Label::new(
                        RichText::new(&text)
                            .monospace()
                            .small()
                            .color(theme::get().ink_soft),
                    )
                    .extend(),
                );
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn journal_keeps_the_last_lines_and_formats_one_per_line() {
        let many: Vec<JournalLine> = (0..JOURNAL_MAX + 20)
            .map(|i| JournalLine {
                step: Some(format!("s{i}")),
                ..Default::default()
            })
            .collect();
        let kept = last_lines(&many);
        assert_eq!(kept.len(), JOURNAL_MAX);
        assert_eq!(kept[0].step.as_deref(), Some("s20"));
        let l = JournalLine {
            step: Some("plan".into()),
            from: Some("pending".into()),
            to: Some("done".into()),
            reason: Some("ok".into()),
            actor: Some("daemon".into()),
            time: Some("10:00".into()),
        };
        assert_eq!(journal_line(&l), "10:00 plan pending → done (ok) · daemon");
        assert_eq!(last_lines(&[]).len(), 0);
    }

    #[test]
    fn journal_shapes() {
        let a: Journal = serde_json::from_str(r#"[{"step":"a"}]"#).unwrap();
        let b: Journal = serde_json::from_str(r#"{"entries":[{"step":"b"}]}"#).unwrap();
        assert_eq!((a.0.len(), b.0[0].step.as_deref()), (1, Some("b")));
    }

    #[test]
    fn assumption_fields_accept_both_namings() {
        let v = serde_json::json!({"rejected_alternative": "B", "choice": "A"});
        assert_eq!(
            assumption_text(&v, &["rejected", "rejected_alternative"]).as_deref(),
            Some("B")
        );
        assert_eq!(assumption_text(&v, &["reason"]), None);
        assert_eq!(
            run_files_path("run a", "x/y z.md"),
            "/runs/run%20a/files/x/y%20z.md"
        );
    }
}
