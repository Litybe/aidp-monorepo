//! Section « Projets »: daemon paths (read-only), shared folders, and the registered repositories.
use super::settings::{hscroll, section, status_ui, waiting};
use super::settings_general::{paths_fields, GeneralUi};
use super::settings_widgets::field;
use crate::actions::ActionState;
use crate::api::{
    keys,
    types::{GatewayStatus, List, Project},
};
use crate::cx::Cx;
use crate::settings_form::{project_add_body, project_put_body};
use crate::theme;
use crate::ui::{self, Tone};
use egui::{RichText, Ui};
use serde_json::{json, Value};
use std::collections::BTreeMap;

const ADD_ID: &str = "settings:projects:add";
const DISCOVER_ID: &str = "settings:projects:discover";

#[derive(Default)]
pub struct ProjectsUi {
    /// Unsaved edits per project id: `(path, test checkout)`.
    edits: BTreeMap<String, (String, String)>,
    msgs: BTreeMap<String, String>,
    new_path: String,
    add_msg: String,
    discover_msg: String,
}

/// The finished call `id`, if any (its reply), and the repository list refetches.
fn done(cx: &mut Cx, id: &str) -> Option<Value> {
    if cx.action_state(id) != ActionState::Done {
        return None;
    }
    let reply = cx.actions.take_result(id)?;
    cx.invalidate(keys::PROJECTS);
    Some(reply)
}

impl ProjectsUi {
    pub fn dirty(&self) -> bool {
        !self.edits.is_empty()
    }

    pub fn ui(&mut self, general: &mut GeneralUi, ui: &mut Ui, cx: &mut Cx) {
        daemon_paths(ui, cx);
        if let Some(data) = general.load(ui, cx) {
            let m = general.meta(&data, cx);
            section(ui, "Dossiers", |ui| paths_fields(general, ui, &m));
            general.bar(ui, cx);
            ui.add_space(theme::GAP);
        }
        let projects = cx.get::<List<Project>>(keys::PROJECTS, "/projects");
        if let Some(reply) = done(cx, DISCOVER_ID) {
            let n = reply
                .as_array()
                .or_else(|| reply.get("added").and_then(Value::as_array))
                .map(Vec::len);
            self.discover_msg = n.map_or("Découverte terminée.".into(), |n| {
                format!("{n} dépôt(s) trouvé(s).")
            });
        }
        if done(cx, ADD_ID).is_some() {
            self.add_msg = "Projet ajouté.".into();
            self.new_path.clear();
        }
        section(ui, "Dépôts enregistrés", |ui| {
            let Some(list) = &projects.data else {
                waiting(ui, &projects, "Projets");
                return;
            };
            ui::muted(
                ui,
                "Les dépôts sur lesquels les flows et les sessions travaillent.",
            );
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.label("Projet courant");
                let shown = cx
                    .project
                    .as_deref()
                    .and_then(|id| list.0.iter().find(|p| p.id == id))
                    .map_or("Tous les projets", |p| p.name.as_str());
                egui::ComboBox::from_id_salt("settings-project")
                    .selected_text(shown)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut *cx.project, None, "Tous les projets");
                        for p in &list.0 {
                            ui.selectable_value(&mut *cx.project, Some(p.id.clone()), &p.name);
                        }
                    });
            });
            ui.add_space(theme::GAP);
            for p in &list.0 {
                self.row(ui, cx, p);
            }
            self.add_ui(ui, cx);
        });
    }

    fn row(&mut self, ui: &mut Ui, cx: &mut Cx, p: &Project) {
        let save_id = format!("settings:project:{}", p.id);
        let rm_id = format!("settings:project:rm:{}", p.id);
        if done(cx, &save_id).is_some() {
            self.msgs.insert(p.id.clone(), "Enregistré.".into());
        }
        done(cx, &rm_id);
        let base_test = p.test_checkout.clone().unwrap_or_default();
        let (mut path, mut test) = self
            .edits
            .get(&p.id)
            .cloned()
            .unwrap_or_else(|| (p.path.clone(), base_test.clone()));
        let state = cx.action_state(&save_id);
        ui.group(|ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(&p.name).family(theme::bold_family()));
                ui::muted(ui, &format!("{} run(s)", p.runs_count));
            });
            field(
                ui,
                "Dépôt",
                "path",
                "Dossier du checkout principal.",
                |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut path).desired_width(ui.available_width()),
                    );
                },
            );
            field(
                ui,
                "Checkout de test",
                "testCheckout",
                "Dossier séparé pour les tests Unity. Vide : aucun.",
                |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut test).desired_width(ui.available_width()),
                    );
                },
            );
            let dirty = path.trim() != p.path || test.trim() != base_test;
            ui.horizontal_wrapped(|ui| {
                let pending = state == ActionState::Pending;
                if ui
                    .add_enabled(
                        dirty && !pending && !path.trim().is_empty(),
                        egui::Button::new("Enregistrer"),
                    )
                    .clicked()
                {
                    self.msgs.remove(&p.id);
                    cx.put(
                        &save_id,
                        &format!("/projects/{}", p.id),
                        Some(project_put_body(&path, &test)),
                        None,
                    );
                }
                if ui
                    .add_enabled(dirty && !pending, egui::Button::new("Annuler"))
                    .clicked()
                {
                    path = p.path.clone();
                    test = base_test.clone();
                }
                if ui::confirm_button(ui, &rm_id, "Retirer", Tone::Danger) {
                    cx.delete(&rm_id, &format!("/projects/{}", p.id), None, None);
                }
                if dirty {
                    ui.label(
                        RichText::new("modifications non enregistrées").color(Tone::Warn.color()),
                    );
                }
                status_ui(ui, &state, self.msgs.get(&p.id).map_or("", String::as_str));
                if let ActionState::Failed(e) = cx.action_state(&rm_id) {
                    ui.colored_label(Tone::Danger.color(), e.to_string());
                }
            });
        });
        if path.trim() != p.path || test.trim() != base_test {
            self.edits.insert(p.id.clone(), (path, test));
        } else {
            self.edits.remove(&p.id);
        }
        ui.add_space(4.0);
    }

    fn add_ui(&mut self, ui: &mut Ui, cx: &mut Cx) {
        ui.add_space(theme::GAP);
        field(
            ui,
            "Ajouter un projet",
            "",
            "Chemin d'un dépôt git existant.",
            |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.new_path)
                            .hint_text("D:/chemin/du/depot")
                            .desired_width(ui.available_width().min(420.0)),
                    );
                    let body = project_add_body(&self.new_path);
                    let state = cx.action_state(ADD_ID);
                    if ui
                        .add_enabled(
                            body.is_some() && state != ActionState::Pending,
                            egui::Button::new("Ajouter un projet"),
                        )
                        .clicked()
                    {
                        self.add_msg.clear();
                        cx.post(ADD_ID, "/projects", body, None);
                    }
                    status_ui(ui, &state, &self.add_msg);
                });
            },
        );
        ui.horizontal_wrapped(|ui| {
            let state = cx.action_state(DISCOVER_ID);
            if ui
                .add_enabled(
                    state != ActionState::Pending,
                    egui::Button::new("Découvrir les dépôts voisins"),
                )
                .on_hover_text("Cherche les dépôts git voisins des projets déjà enregistrés.")
                .clicked()
            {
                self.discover_msg.clear();
                cx.post(DISCOVER_ID, "/projects/discover", Some(json!({})), None);
            }
            status_ui(ui, &state, &self.discover_msg);
        });
    }
}

/// Where the daemon keeps its state (read-only).
fn daemon_paths(ui: &mut Ui, cx: &mut Cx) {
    let Some(s) = cx
        .get::<GatewayStatus>(keys::GATEWAY_STATUS, "/gateway/status")
        .data
    else {
        return;
    };
    section(ui, "Chemins du daemon", |ui| {
        ui::muted(ui, "Lecture seule : décidés au démarrage du daemon.");
        hscroll(ui).id_salt("paths-scroll").show(ui, |ui| {
            egui::Grid::new("daemon-paths").show(ui, |ui| {
                for (k, v) in [
                    (
                        "Coffre actif",
                        s.vault.clone().unwrap_or("désactivé".into()),
                    ),
                    ("État du daemon", s.state_dir.clone()),
                    ("Skill", s.skill_root.clone().unwrap_or("—".into())),
                    ("Démarré", s.started_at.clone()),
                ] {
                    ui::muted(ui, k);
                    ui.label(v);
                    ui.end_row();
                }
            });
        });
    });
}
