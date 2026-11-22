//! Page « Unity » (port of `aidp-studio/src/pages/unity`).
pub mod queue;

use crate::api::{keys, types::*};
use crate::cx::Cx;
use crate::{format, theme, ui};
use egui::{RichText, Ui};

#[derive(Default)]
pub struct UnityPage {
    confirming: bool,
}

const RELEASE: &str = "unity-release";

/// Coloured dot + text.
pub fn dot(ui: &mut Ui, ok: Option<bool>, text: &str) {
    let tone = match ok {
        Some(true) => ui::Tone::Ok,
        Some(false) => ui::Tone::Danger,
        None => ui::Tone::Muted,
    };
    ui.label(RichText::new("•").color(tone.color()));
    ui.label(text);
}

fn plural(n: usize, word: &str) -> String {
    format!("{n} {word}{}", if n > 1 { "s" } else { "" })
}

pub fn compile_headline(c: &CompileResult) -> String {
    if c.ok {
        "réussie".into()
    } else {
        plural(c.errors.len(), "erreur")
    }
}

impl UnityPage {
    pub fn ui(&mut self, ui: &mut Ui, cx: &mut Cx) {
        ui::page_title(ui, "Unity");
        let Some(p) = cx.scope() else {
            cx.pick_project(ui);
            return;
        };
        let key = format!("{}/{p}", keys::UNITY_STATUS);
        let qs = crate::pages::memory::query_string(&[("project", &p)]);
        let q = cx.get::<UnityStatus>(&key, &format!("/unity/status{qs}"));
        if ui::query_ui(ui, &q, |_, _| {}) {
            cx.store.retry(&key);
        }
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_max_width(760.0);
                if let Some(s) = q.data.as_deref() {
                    self.editor(ui, &s.editor);
                    self.lock(ui, cx, &s.lock);
                    compile(ui, s.last_compile.as_ref());
                    playtest(ui, s.last_playtest.as_ref());
                }
                queue::card(ui, cx);
                ui::card(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new("Scénarios et recordings").family(crate::theme::bold_family()));
                    ui.label(
                        RichText::new(
                            "P7 : bibliothèque de scénarios, non-régression et enregistrement de repro.",
                        )
                        .size(theme::SIZE_SMALL)
                        .color(theme::get().ink_faint),
                    );
                });
            });
    }

    fn editor(&self, ui: &mut Ui, e: &UnityEditor) {
        section(ui, "Éditeur", |ui| {
            ui.horizontal(|ui| {
                dot(
                    ui,
                    Some(e.running).filter(|r| *r),
                    if e.running { "ouvert" } else { "fermé" },
                );
                if let (Some(pid), true) = (e.pid, e.running) {
                    ui::muted(ui, &format!("PID {pid}"));
                }
            });
            let path = e.project_path.as_deref().unwrap_or("projet inconnu");
            ui.add(egui::Label::new(RichText::new(path).color(theme::get().ink_muted)).truncate())
                .on_hover_text(path);
        });
    }

    fn lock(&mut self, ui: &mut Ui, cx: &mut Cx, lock: &UnityLock) {
        section(ui, "Verrou unity-editor", |ui| {
            if !lock.held {
                ui::muted(ui, "Libre.");
                return;
            }
            match &lock.holder {
                Some(h) => {
                    egui::Grid::new("unity-lock").show(ui, |ui| {
                        ui::muted(ui, "Détenteur");
                        ui.label(format!("{} ({})", ticket_label(&h.ticket_key), h.flow_key));
                        ui.end_row();
                        ui::muted(ui, "Étape");
                        ui.label(&h.step_id);
                        ui.end_row();
                        ui::muted(ui, "Depuis");
                        ui.label(format::datetime_iso(Some(&h.since)));
                        ui.end_row();
                    });
                }
                None => {
                    ui.label("Verrou pris, détenteur inconnu.");
                }
            }
            if !self.confirming {
                if ui.button("Libérer").clicked() {
                    self.confirming = true;
                }
            } else {
                ui.label(
                    RichText::new("Libérer le verrou ? L'étape en cours perd l'éditeur.")
                        .color(ui::Tone::Warn.color()),
                );
                ui.horizontal(|ui| {
                    let pending = cx.action_state(RELEASE) == crate::actions::ActionState::Pending;
                    if ui
                        .add_enabled(
                            !pending,
                            egui::Button::new(
                                RichText::new("Confirmer la libération")
                                    .color(ui::Tone::Danger.color()),
                            ),
                        )
                        .clicked()
                    {
                        let body = cx
                            .project
                            .as_ref()
                            .map(|p| serde_json::json!({ "project": p }));
                        cx.post(RELEASE, "/unity/lock/release", body, Some("Verrou libéré"));
                        self.confirming = false;
                    }
                    if ui.button("Annuler").clicked() {
                        self.confirming = false;
                    }
                });
            }
        });
        ui::settle::on_done(cx, RELEASE, &[keys::UNITY]);
    }
}

fn section(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) {
    ui::card(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new(title).family(crate::theme::bold_family()));
        add(ui);
    });
    ui.add_space(theme::GAP);
}

fn compile(ui: &mut Ui, c: Option<&CompileResult>) {
    section(ui, "Dernière compile gate", |ui| {
        let Some(c) = c else {
            ui::muted(ui, "Aucune compile enregistrée.");
            return;
        };
        ui.horizontal_wrapped(|ui| {
            dot(ui, Some(c.ok), &compile_headline(c));
            ui::muted(
                ui,
                &format!(
                    "{} · {} · {}",
                    plural(c.warnings as usize, "avertissement"),
                    format::duration(c.duration_ms),
                    format::datetime_iso(Some(&c.finished_at))
                ),
            );
        });
        if !c.errors.is_empty() {
            egui::ScrollArea::vertical()
                .max_height(256.0)
                .show(ui, |ui| {
                    for e in &c.errors {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                RichText::new(format!("{}:{}", e.file, e.line))
                                    .monospace()
                                    .size(theme::SIZE_SMALL)
                                    .color(ui::Tone::Danger.color()),
                            );
                            ui.label(
                                RichText::new(&e.message)
                                    .monospace()
                                    .size(theme::SIZE_SMALL),
                            );
                        });
                    }
                });
        }
    });
}

fn playtest(ui: &mut Ui, p: Option<&Playtest>) {
    section(ui, "Dernier playtest", |ui| match p {
        Some(p) => {
            ui.horizontal_wrapped(|ui| {
                dot(
                    ui,
                    Some(p.passed),
                    if p.passed { "réussi" } else { "échoué" },
                );
                ui::muted(
                    ui,
                    &format!("{} · {}", p.id, format::datetime_iso(Some(&p.finished_at))),
                );
            });
        }
        None => ui::muted(ui, "Aucun playtest enregistré."),
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headline() {
        let mut c = CompileResult {
            ok: true,
            ..Default::default()
        };
        assert_eq!(compile_headline(&c), "réussie");
        c.ok = false;
        c.errors = vec![CompileError::default()];
        assert_eq!(compile_headline(&c), "1 erreur");
        c.errors.push(CompileError::default());
        assert_eq!(compile_headline(&c), "2 erreurs");
    }
}
