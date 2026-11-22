//! Page « Réglages »: routage, modèles, slots, projet, catalogues, connexion (port of `pages/settings`).
use crate::actions::ActionState;
use crate::api::{
    keys,
    types::{DispatcherState, GatewayStatus, List, Project},
};
use crate::cx::Cx;
use crate::forms::{
    self, CatalogFlow, CatalogTemplate, ModelPolicy, Routing, RuleDraft, CAT_FLOWS, CAT_TEMPLATES,
    MODEL_IDS, ROUTES, TRACKS,
};
use crate::theme;
use crate::ui::{self, Tone};
use egui::{RichText, Ui};
use serde::Deserialize;
use serde_json::Value;

const ROUTING_ID: &str = "settings:routing";
const MODELS_ID: &str = "settings:models";
const USAGE_DAYS: u64 = 30;

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct ModelsSettings {
    models: ModelPolicy,
    routes: Vec<String>,
    stages: Vec<String>,
    tiers: Vec<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Bucket {
    key: String,
    sessions: f64,
    total_tokens: f64,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Usage {
    buckets: Vec<Bucket>,
}

/// `YYYY-MM-DD` (UTC) of `days` days before `now_ms`.
pub fn since_date(days: u64, now_ms: f64) -> String {
    let d = (now_ms / 86_400_000.0).floor() as i64 - days as i64;
    // Howard Hinnant's civil-from-days.
    let z = d + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

#[derive(Default)]
struct RoutingUi {
    form: Routing,
    raw: String,
    raw_open: bool,
    raw_error: String,
    pending_flow: String,
    saved: String,
}

#[derive(Default)]
struct ModelsUi {
    models: ModelPolicy,
    saved: String,
}

#[derive(Default)]
pub struct SettingsPage {
    /// Frame of the last draw: a gap means the page was left, so the forms reload (like a React remount).
    last_frame: u64,
    routing: Option<RoutingUi>,
    models: Option<ModelsUi>,
    from: String,
    url: String,
    token: String,
    remember: bool,
}

/// A select over `ids` (+ the current value when the catalog does not know it). `Some` when changed.
fn pick(
    ui: &mut Ui,
    salt: impl std::hash::Hash,
    current: &str,
    ids: &[String],
    empty: &str,
) -> Option<String> {
    let mut out = None;
    egui::ComboBox::from_id_salt(salt)
        .selected_text(if current.is_empty() { empty } else { current })
        .show_ui(ui, |ui| {
            if ui.selectable_label(current.is_empty(), empty).clicked() {
                out = Some(String::new());
            }
            let extra = (!current.is_empty() && !ids.iter().any(|i| i == current))
                .then(|| current.to_string());
            for id in ids.iter().chain(extra.iter()) {
                if ui.selectable_label(id == current, id).clicked() {
                    out = Some(id.clone());
                }
            }
        });
    out
}

fn strs(a: &[&str]) -> Vec<String> {
    a.iter().map(|s| s.to_string()).collect()
}

/// Save outcome line: error (with the daemon's validation messages), or what was saved.
fn status_ui(ui: &mut Ui, state: &ActionState, saved: &str) {
    match state {
        ActionState::Failed(e) => {
            ui.colored_label(Tone::Danger.color(), e.to_string());
        }
        ActionState::Pending => {}
        _ if !saved.is_empty() => {
            ui.colored_label(Tone::Ok.color(), saved);
        }
        _ => {}
    }
}

fn saved_text(reply: &Value) -> String {
    if reply.get("reloadRequired").and_then(Value::as_bool) == Some(true) {
        "Enregistré : redémarrage du daemon requis.".into()
    } else if reply.get("changed").and_then(Value::as_bool) == Some(false) {
        "Déjà à jour, rien n'a été réécrit.".into()
    } else {
        "Enregistré.".into()
    }
}

fn section(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) {
    ui::card(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new(title).family(crate::theme::bold_family()));
        ui.add_space(4.0);
        add(ui);
    });
    ui.add_space(theme::GAP);
}

/// Query error / loading line when there is nothing to draw yet.
fn waiting<T>(ui: &mut Ui, q: &crate::store::Query<T>, what: &str) -> bool {
    if q.data.is_some() {
        return false;
    }
    if let Some(e) = &q.error {
        ui.colored_label(
            Tone::Danger.color(),
            if e.is_not_found() {
                format!("{what} : bientôt disponible")
            } else {
                e.to_string()
            },
        );
    } else {
        ui::muted(ui, "Chargement…");
    }
    true
}

impl SettingsPage {
    pub fn ui(&mut self, ui: &mut Ui, cx: &mut Cx) {
        let frame = ui.ctx().cumulative_pass_nr();
        if frame > self.last_frame + 1 || self.from.is_empty() {
            *self = SettingsPage {
                from: since_date(USAGE_DAYS, crate::format::now_ms()),
                url: cx.client.base(),
                ..Default::default()
            };
        }
        self.last_frame = frame;
        ui::page_title(ui, "Réglages");
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                self.routing_card(ui, cx);
                self.models_card(ui, cx);
                slots_card(ui, cx);
                project_card(ui, cx);
                catalog_card(ui, cx);
                notify_card(ui, cx);
                self.connection_card(ui, cx);
            });
    }

    fn routing_card(&mut self, ui: &mut Ui, cx: &mut Cx) {
        let q = cx.get::<Value>(&keys::settings("routing"), "/settings/routing");
        let flows = cx
            .get::<List<CatalogFlow>>(CAT_FLOWS, "/catalog/flows")
            .data;
        let templates = cx
            .get::<List<CatalogTemplate>>(CAT_TEMPLATES, "/catalog/templates")
            .data;
        let flow_ids: Vec<String> = flows
            .as_deref()
            .map_or(vec![], |l| l.0.iter().map(|f| f.id.clone()).collect());
        let template_ids: Vec<String> = templates
            .as_deref()
            .map_or(vec![], |l| l.0.iter().map(|f| f.id.clone()).collect());
        let state = cx.action_state(ROUTING_ID);
        section(ui, "Routage labels vers flow", |ui| {
            if waiting(ui, &q, "Routage") {
                return;
            }
            let Some(data) = &q.data else { return };
            let r = self.routing.get_or_insert_with(|| RoutingUi {
                form: Routing::from_json(data),
                ..Default::default()
            });
            if state == ActionState::Done {
                if let Some(reply) = cx.actions.take_result(ROUTING_ID) {
                    r.saved = saved_text(&reply);
                    cx.invalidate(&keys::settings("routing"));
                }
            }
            routing_form(ui, r, &flow_ids, &template_ids);
            ui.horizontal(|ui| {
                let pending = state == ActionState::Pending;
                if ui
                    .add_enabled(!pending, egui::Button::new("Enregistrer le routage"))
                    .clicked()
                {
                    r.saved.clear();
                    cx.put(
                        ROUTING_ID,
                        "/settings/routing",
                        Some(r.form.to_json()),
                        None,
                    );
                }
                status_ui(ui, &state, &r.saved);
            });
        });
    }

    fn models_card(&mut self, ui: &mut Ui, cx: &mut Cx) {
        let q = cx.get::<ModelsSettings>(&keys::settings("models"), "/settings/models");
        let usage = cx.get::<Usage>(
            &format!("{}/stage/{}", keys::USAGE, self.from),
            &format!("/usage?groupBy=stage&from={}", self.from),
        );
        let state = cx.action_state(MODELS_ID);
        section(ui, "Politique de modèles (route x stage)", |ui| {
            if waiting(ui, &q, "Politique de modèles") {
                return;
            }
            let Some(s) = &q.data else { return };
            let m = self.models.get_or_insert_with(|| ModelsUi {
                models: s.models.clone(),
                ..Default::default()
            });
            if state == ActionState::Done {
                if let Some(reply) = cx.actions.take_result(MODELS_ID) {
                    m.saved = saved_text(&reply);
                    cx.invalidate(&keys::settings("models"));
                }
            }
            let routes = if s.routes.is_empty() {
                strs(&ROUTES)
            } else {
                s.routes.clone()
            };
            let tiers = if s.tiers.is_empty() {
                strs(&MODEL_IDS)
            } else {
                s.tiers.clone()
            };
            let averages: std::collections::HashMap<&str, f64> = usage
                .data
                .as_deref()
                .map(|u| {
                    u.buckets
                        .iter()
                        .filter(|b| b.sessions > 0.0)
                        .map(|b| (b.key.as_str(), b.total_tokens / b.sessions))
                        .collect()
                })
                .unwrap_or_default();
            egui::ScrollArea::horizontal()
                .id_salt("models-scroll")
                .show(ui, |ui| {
                    egui::Grid::new("models-grid").striped(true).show(ui, |ui| {
                        ui::muted(ui, "Stage");
                        for r in &routes {
                            ui::muted(ui, r);
                        }
                        ui::muted(ui, "Moy. tokens / session");
                        ui.end_row();
                        for stage in forms::stage_rows(&s.stages, &m.models) {
                            ui.label(&stage);
                            for route in &routes {
                                let cur = m
                                    .models
                                    .get(route)
                                    .and_then(|st| st.get(&stage))
                                    .cloned()
                                    .unwrap_or_default();
                                if let Some(v) =
                                    pick(ui, ("model", route, &stage), &cur, &tiers, "défaut")
                                {
                                    m.models
                                        .entry(route.clone())
                                        .or_default()
                                        .insert(stage.clone(), v);
                                }
                            }
                            ui::muted(
                                ui,
                                &averages
                                    .get(stage.as_str())
                                    .map_or("—".to_string(), |a| crate::format::tokens(*a)),
                            );
                            ui.end_row();
                        }
                    });
                });
            ui.horizontal_wrapped(|ui| {
                let pending = state == ActionState::Pending;
                if ui
                    .add_enabled(!pending, egui::Button::new("Enregistrer les modèles"))
                    .clicked()
                {
                    m.saved.clear();
                    let body = serde_json::json!({ "models": forms::clean_models(&m.models) });
                    cx.put(MODELS_ID, "/settings/models", Some(body), None);
                }
                status_ui(ui, &state, &m.saved);
            });
        });
    }

    fn connection_card(&mut self, ui: &mut Ui, cx: &mut Cx) {
        section(ui, "Connexion", |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label("Daemon");
                ui.add(
                    egui::TextEdit::singleline(&mut self.url)
                        .desired_width(320.0_f32.min(ui.available_width())),
                );
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("Jeton");
                ui.add(
                    egui::TextEdit::singleline(&mut self.token)
                        .password(true)
                        .hint_text(if cx.client.has_token() {
                            "défini"
                        } else {
                            "aucun"
                        })
                        .desired_width(320.0_f32.min(ui.available_width())),
                );
                ui.checkbox(&mut self.remember, "Se souvenir");
            });
            ui.horizontal_wrapped(|ui| {
                let url = self.url.trim().to_string();
                if ui
                    .add_enabled(
                        !url.is_empty(),
                        egui::Button::new("Enregistrer et reconnecter"),
                    )
                    .clicked()
                {
                    let token = Some(self.token.trim().to_string()).filter(|t| !t.is_empty());
                    cx.connect(&url, token, self.remember);
                    self.token.clear();
                }
                if ui
                    .button("Oublier le jeton enregistré")
                    .on_hover_text(
                        "Le jeton n'est plus écrit sur disque; la session en cours continue.",
                    )
                    .clicked()
                {
                    cx.connect(&cx.client.base(), None, false);
                }
                if ui::confirm_button(ui, "settings-logout", "Se déconnecter", Tone::Danger) {
                    cx.logout();
                }
            });
        });
    }
}

fn routing_form(ui: &mut Ui, r: &mut RoutingUi, flow_ids: &[String], template_ids: &[String]) {
    ui.horizontal(|ui| {
        ui.label("Track par défaut");
        let cur = r.form.track.clone();
        if let Some(v) = pick(ui, "rt-track", &cur, &strs(&TRACKS), "aucun") {
            r.form.track = v;
        }
    });
    ui.add_space(4.0);
    ui::muted(ui, "Flows ciblés (flow, template, route, track)");
    if r.form.repos.is_empty() {
        ui::muted(ui, "Aucune cible : ajoutez les flows connus du daemon.");
    } else {
        let mut remove = None;
        let names: Vec<String> = r.form.repos.keys().cloned().collect();
        egui::ScrollArea::horizontal()
            .id_salt("repos-scroll")
            .show(ui, |ui| {
                egui::Grid::new("repos-grid").striped(true).show(ui, |ui| {
                    for h in ["Cible", "Flow", "Template", "Route", "Track", ""] {
                        ui::muted(ui, h);
                    }
                    ui.end_row();
                    for name in &names {
                        ui.add(egui::Label::new(name).truncate())
                            .on_hover_text(name);
                        let get = |r: &RoutingUi, f: &str| {
                            r.form.repos[name]
                                .get(f)
                                .and_then(Value::as_str)
                                .unwrap_or_default()
                                .to_string()
                        };
                        for (field, ids, empty) in [
                            ("flow", flow_ids.to_vec(), "flow : aucun"),
                            ("template", template_ids.to_vec(), "template : aucun"),
                            ("route", strs(&ROUTES), "route : nom"),
                            ("track", strs(&TRACKS), "track : défaut"),
                        ] {
                            let cur = get(r, field);
                            if let Some(v) = pick(ui, ("repo", name, field), &cur, &ids, empty) {
                                r.form.set_field(name, field, &v);
                            }
                        }
                        if ui.button("Retirer").clicked() {
                            remove = Some(name.clone());
                        }
                        ui.end_row();
                    }
                });
            });
        if let Some(n) = remove {
            r.form.repos.remove(&n);
        }
    }
    let missing = r.form.missing_flows(flow_ids);
    ui.horizontal_wrapped(|ui| {
        let all = if missing.is_empty() {
            "Ajouter tous les flows connus".to_string()
        } else {
            format!("Ajouter tous les flows connus ({})", missing.len())
        };
        if ui
            .add_enabled(!missing.is_empty(), egui::Button::new(all))
            .clicked()
        {
            r.form.add_flows(&missing);
            r.pending_flow.clear();
        }
        let cur = r.pending_flow.clone();
        if let Some(v) = pick(ui, "rt-add", &cur, &missing, "Choisir un flow…") {
            r.pending_flow = v;
        }
        if ui
            .add_enabled(
                !r.pending_flow.is_empty(),
                egui::Button::new("Ajouter ce flow"),
            )
            .clicked()
        {
            r.form.add_flows(&[std::mem::take(&mut r.pending_flow)]);
        }
    });
    ui.add_space(theme::GAP);
    ui::muted(ui, "Règles (la première qui correspond gagne)");
    let targets: Vec<String> = r.form.repos.keys().cloned().collect();
    let mut remove = None;
    let known: Vec<String> = ROUTES.iter().map(|x| format!("aidp:{x}")).collect();
    for (i, rule) in r.form.rules.iter_mut().enumerate() {
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut rule.labels)
                    .hint_text("labels : aidp:art, pixel:*")
                    .desired_width(170.0),
            );
            if let Some(l) =
                pick(ui, ("rule-label", i), "", &known, "+ label").filter(|l| !l.is_empty())
            {
                rule.add_label(&l);
            }
            ui.add(
                egui::TextEdit::singleline(&mut rule.keywords)
                    .hint_text("mots-clés : sprite, tileset")
                    .desired_width(170.0),
            );
            ui.label("vers");
            let cur = rule.service.clone();
            if let Some(v) = pick(ui, ("rule-svc", i), &cur, &targets, "cible…") {
                rule.service = v;
            }
            if ui.button("Retirer").clicked() {
                remove = Some(i);
            }
            if !rule.others.is_empty() {
                let d: Vec<String> = rule
                    .others
                    .iter()
                    .map(|(k, v)| {
                        format!("{k}: {}", v.as_str().map_or(v.to_string(), String::from))
                    })
                    .collect();
                ui::muted(ui, &d.join(" · "));
            }
        });
    }
    if let Some(i) = remove {
        r.form.rules.remove(i);
    }
    if ui.button("Ajouter une règle").clicked() {
        r.form.rules.push(RuleDraft {
            service: targets.first().cloned().unwrap_or_default(),
            ..Default::default()
        });
    }
    ui.add_space(theme::GAP);
    let head = egui::CollapsingHeader::new("Édition avancée (JSON brut)").show(ui, |ui| {
        if !r.raw_open {
            r.raw_open = true;
            r.raw = serde_json::to_string_pretty(&r.form.to_json()).unwrap_or_default();
        }
        ui.label("Routage JSON");
        ui.add(
            egui::TextEdit::multiline(&mut r.raw)
                .code_editor()
                .desired_rows(10)
                .desired_width(f32::INFINITY),
        );
        ui.horizontal_wrapped(|ui| {
            if ui.button("Appliquer au formulaire").clicked() {
                r.raw_error = r.form.apply_raw(&r.raw).err().unwrap_or_default();
            }
            if !r.raw_error.is_empty() {
                ui.colored_label(Tone::Danger.color(), &r.raw_error);
            }
        });
    });
    if head.fully_closed() {
        r.raw_open = false;
    }
    ui.add_space(theme::GAP);
}

fn notify_card(ui: &mut Ui, cx: &mut Cx) {
    section(ui, "Notifications Windows", |ui| {
        for (key, label) in [
            (
                crate::notify::PREF_WAIT,
                "Un agent ou un flow attend ma réponse (question, merge à approuver)",
            ),
            (
                crate::notify::PREF_DONE,
                "Un flow ou un ticket est terminé (échec et escalade inclus)",
            ),
        ] {
            let mut on = cx.prefs().parse::<bool>(key).unwrap_or(true);
            if ui.checkbox(&mut on, label).changed() {
                cx.prefs().set(key, &on.to_string());
            }
        }
    });
}

fn slots_card(ui: &mut Ui, cx: &mut Cx) {
    let q = cx.get::<DispatcherState>(keys::DISPATCHER, "/dispatcher");
    section(ui, "Slots du dispatcher", |ui| {
        if waiting(ui, &q, "Slots") {
            return;
        }
        if let Some(d) = &q.data {
            ui.label(if d.slots.max > 0 {
                format!("{} utilisés sur {}", d.slots.used, d.slots.max)
            } else {
                "non communiqués par le daemon".to_string()
            });
        }
    });
}

fn project_card(ui: &mut Ui, cx: &mut Cx) {
    let status = cx
        .get::<GatewayStatus>(keys::GATEWAY_STATUS, "/gateway/status")
        .data;
    let projects = cx.get::<List<Project>>(keys::PROJECTS, "/projects").data;
    section(ui, "Projet et chemins", |ui| {
        if let Some(s) = &status {
            egui::ScrollArea::horizontal()
                .id_salt("paths-scroll")
                .show(ui, |ui| {
                    egui::Grid::new("daemon-paths").show(ui, |ui| {
                        for (k, v) in [
                            ("Vault", s.vault.clone().unwrap_or("désactivé".into())),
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
        }
        if let Some(list) = &projects {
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
                    .truncate()
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut *cx.project, None, "Tous les projets");
                        for p in &list.0 {
                            ui.selectable_value(&mut *cx.project, Some(p.id.clone()), &p.name);
                        }
                    });
            });
            for p in &list.0 {
                ui.horizontal_wrapped(|ui| {
                    ui.label(&p.name);
                    ui.add(
                        egui::Label::new(RichText::new(&p.path).color(theme::get().ink_faint))
                            .truncate(),
                    )
                    .on_hover_text(&p.path);
                });
            }
        }
    });
}

fn catalog_card(ui: &mut Ui, cx: &mut Cx) {
    let flows = cx.get::<List<CatalogFlow>>(CAT_FLOWS, "/catalog/flows");
    let templates = cx.get::<List<CatalogTemplate>>(CAT_TEMPLATES, "/catalog/templates");
    section(ui, "Catalogues", |ui| {
        let stacked = ui.available_width() < 560.0;
        if stacked {
            ui.label(RichText::new("Flows").color(theme::get().ink_muted));
            if !waiting(ui, &flows, "Catalogue des flows") {
                for f in flows.data.iter().flat_map(|l| &l.0) {
                    let r = ui.label(f.name.as_deref().unwrap_or(&f.id));
                    if let Some(d) = &f.description {
                        r.on_hover_text(d);
                    }
                }
            }
            ui.label(RichText::new("Templates").color(theme::get().ink_muted));
            if !waiting(ui, &templates, "Catalogue des templates") {
                for t in templates.data.iter().flat_map(|l| &l.0) {
                    ui.label(match t.stage_count {
                        Some(n) => format!("{} · {n} stages", t.id),
                        None => t.id.clone(),
                    });
                }
            }
            return;
        }
        ui.columns(2, |cols| {
            cols[0].label(RichText::new("Flows").color(theme::get().ink_muted));
            if !waiting(&mut cols[0], &flows, "Catalogue des flows") {
                for f in flows.data.iter().flat_map(|l| &l.0) {
                    let r = cols[0].label(f.name.as_deref().unwrap_or(&f.id));
                    if let Some(d) = &f.description {
                        r.on_hover_text(d);
                    }
                }
            }
            cols[1].label(RichText::new("Templates").color(theme::get().ink_muted));
            if !waiting(&mut cols[1], &templates, "Catalogue des templates") {
                for t in templates.data.iter().flat_map(|l| &l.0) {
                    cols[1].label(match t.stage_count {
                        Some(n) => format!("{} · {n} stages", t.id),
                        None => t.id.clone(),
                    });
                }
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn since_date_utc() {
        assert_eq!(since_date(0, 0.0), "1970-01-01");
        assert_eq!(since_date(30, 1_700_000_000_000.0), "2023-10-15");
        assert_eq!(since_date(1, 951_782_400_000.0), "2000-02-28"); // 2000-02-29 minus 1 day
    }

    #[test]
    fn saved_messages() {
        use serde_json::json;
        assert_eq!(saved_text(&json!({"changed":true})), "Enregistré.");
        assert!(saved_text(&json!({"changed":false})).starts_with("Déjà"));
        assert!(saved_text(&json!({"reloadRequired":true})).contains("redémarrage"));
    }
}
