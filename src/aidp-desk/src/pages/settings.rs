//! Page « Réglages »: side menu + one section at a time (Général, Projets, Fournisseurs, Routage,
//! Modèles, Système, Avancé). This file holds the shell and the routing / models / advanced cards.
use super::settings_general::GeneralUi;
use super::settings_projects::ProjectsUi;
use super::settings_providers::{Part, ProvidersUi};
use super::settings_widgets::{chips_text_ui, field, save_bar};
use crate::actions::ActionState;
use crate::api::{
    keys,
    types::{DispatcherState, List},
};
use crate::cx::Cx;
use crate::forms::{
    self, tier_label, CatalogFlow, CatalogTemplate, ModelPolicy, Routing, RuleDraft, CAT_FLOWS,
    CAT_TEMPLATES, MODEL_IDS, ROUTES, TRACKS,
};
use crate::settings_form::{move_item, switch_guard, Section, Switch};
use crate::theme;
use crate::ui::{self, Tone};
use egui::{RichText, Ui};
use serde::Deserialize;
use serde_json::Value;

const ROUTING_ID: &str = "settings:routing";
const MODELS_ID: &str = "settings:models";
const USAGE_DAYS: u64 = 30;
const PREF_SECTION: &str = "settings.section";
/// Width of the side menu.
const MENU_W: f32 = 150.0;

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub(super) struct ModelsSettings {
    pub models: ModelPolicy,
    pub routes: Vec<String>,
    pub stages: Vec<String>,
    pub tiers: Vec<String>,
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
    /// What the daemon holds: the unsaved-changes check compares against it.
    base: Routing,
    raw: String,
    raw_error: String,
    pending_flow: String,
    saved: String,
}

#[derive(Default)]
struct ModelsUi {
    models: ModelPolicy,
    base: ModelPolicy,
    saved: String,
}

#[derive(Default)]
pub struct SettingsPage {
    /// Frame of the last draw: a gap means the page was left, so the forms reload (like a React remount).
    last_frame: u64,
    section: Section,
    /// Section asked while the current one has unsaved changes (waits for the user's answer).
    pending: Option<Section>,
    general: GeneralUi,
    projects: ProjectsUi,
    routing: Option<RoutingUi>,
    models: Option<ModelsUi>,
    providers: ProvidersUi,
    system: Option<super::settings_system::SystemUi>,
    from: String,
}

/// A select over `ids` (+ the current value when the catalog does not know it). `Some` when changed.
pub(super) fn pick(
    ui: &mut Ui,
    salt: impl std::hash::Hash,
    current: &str,
    ids: &[String],
    empty: &str,
) -> Option<String> {
    let mut out = None;
    egui::ComboBox::from_id_salt(salt)
        .selected_text(if current.is_empty() {
            empty.to_string()
        } else {
            tier_label(current)
        })
        .show_ui(ui, |ui| {
            if ui.selectable_label(current.is_empty(), empty).clicked() {
                out = Some(String::new());
            }
            let extra = (!current.is_empty() && !ids.iter().any(|i| i == current))
                .then(|| current.to_string());
            for id in ids.iter().chain(extra.iter()) {
                if ui.selectable_label(id == current, tier_label(id)).clicked() {
                    out = Some(id.clone());
                }
            }
        });
    out
}

pub(super) fn strs(a: &[&str]) -> Vec<String> {
    a.iter().map(|s| s.to_string()).collect()
}

/// Save outcome line: error (with the daemon's validation messages), or what was saved.
pub(super) fn status_ui(ui: &mut Ui, state: &ActionState, saved: &str) {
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

pub(super) fn saved_text(reply: &Value) -> String {
    if reply.get("reloadRequired").and_then(Value::as_bool) == Some(true) {
        "Enregistré : redémarrage du daemon requis.".into()
    } else if reply.get("changed").and_then(Value::as_bool) == Some(false) {
        "Déjà à jour, rien n'a été réécrit.".into()
    } else {
        "Enregistré.".into()
    }
}

pub(super) fn section(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) {
    ui::card(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new(title).family(crate::theme::bold_family()));
        ui.add_space(4.0);
        add(ui);
    });
    ui.add_space(theme::GAP);
}

/// Query error / loading line when there is nothing to draw yet.
pub(super) fn waiting<T>(ui: &mut Ui, q: &crate::store::Query<T>, what: &str) -> bool {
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
                general: GeneralUi::new(cx.client.base()),
                section: cx
                    .prefs()
                    .get(PREF_SECTION)
                    .and_then(Section::from_key)
                    .unwrap_or_default(),
                ..Default::default()
            };
        }
        self.last_frame = frame;
        ui::page_title(ui, "Réglages");
        if ui.available_width() < theme::BP_NARROW {
            self.picker(ui, cx);
            self.content(ui, cx);
        } else {
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(
                    egui::vec2(MENU_W, ui.available_height()),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| self.menu(ui, cx),
                );
                ui.separator();
                ui.vertical(|ui| self.content(ui, cx));
            });
        }
    }

    /// Unsaved edits of `s`.
    fn dirty(&self, s: Section) -> bool {
        match s {
            Section::General => self.general.dirty(),
            Section::Projects => self.general.dirty() || self.projects.dirty(),
            Section::Providers => self.providers.dirty(),
            Section::Routing => {
                self.providers.dirty() || self.routing.as_ref().is_some_and(|r| r.form != r.base)
            }
            Section::Models => self
                .models
                .as_ref()
                .is_some_and(|m| forms::clean_models(&m.models) != forms::clean_models(&m.base)),
            Section::System => self
                .system
                .as_ref()
                .is_some_and(super::settings_system::SystemUi::is_dirty),
            Section::Advanced => false,
        }
    }

    /// Forgets the edits of `s` (the form reloads from the daemon).
    fn discard(&mut self, s: Section) {
        match s {
            Section::General => self.general.discard(),
            Section::Projects => {
                self.general.discard();
                self.projects = ProjectsUi::default();
            }
            Section::Providers => self.providers = ProvidersUi::default(),
            Section::Routing => {
                self.providers = ProvidersUi::default();
                self.routing = None;
            }
            Section::Models => self.models = None,
            Section::System => self.system = None,
            Section::Advanced => {}
        }
    }

    fn go(&mut self, to: Section, cx: &mut Cx) {
        self.section = to;
        self.pending = None;
        cx.prefs().set(PREF_SECTION, to.key());
    }

    fn select(&mut self, to: Section, cx: &mut Cx) {
        match switch_guard(self.section, to, self.dirty(self.section)) {
            Switch::Go => self.go(to, cx),
            Switch::Ask => self.pending = Some(to),
        }
    }

    fn label(&self, s: Section) -> String {
        if self.dirty(s) {
            format!("{} •", s.label())
        } else {
            s.label().to_string()
        }
    }

    fn menu(&mut self, ui: &mut Ui, cx: &mut Cx) {
        for s in Section::ALL {
            let r = ui.add_sized(
                [ui.available_width(), theme::BTN_H],
                egui::SelectableLabel::new(self.section == s, self.label(s)),
            );
            if r.clicked() {
                self.select(s, cx);
            }
        }
    }

    /// Narrow window: the menu becomes a select.
    fn picker(&mut self, ui: &mut Ui, cx: &mut Cx) {
        let mut to = None;
        egui::ComboBox::from_id_salt("settings-section")
            .selected_text(self.label(self.section))
            .width(ui.available_width())
            .show_ui(ui, |ui| {
                for s in Section::ALL {
                    if ui
                        .selectable_label(self.section == s, self.label(s))
                        .clicked()
                    {
                        to = Some(s);
                    }
                }
            });
        if let Some(s) = to {
            self.select(s, cx);
        }
        ui.add_space(theme::GAP);
    }

    fn content(&mut self, ui: &mut Ui, cx: &mut Cx) {
        let here = self.section;
        if let Some(to) = self.pending {
            ui::card(ui, |ui| {
                ui.colored_label(
                    Tone::Warn.color(),
                    format!(
                        "Des modifications de « {} » ne sont pas enregistrées. Quitter sans enregistrer ?",
                        here.label()
                    ),
                );
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Quitter sans enregistrer").clicked() {
                        self.discard(here);
                        self.go(to, cx);
                    }
                    if ui.button("Rester").clicked() {
                        self.pending = None;
                    }
                });
            });
            ui.add_space(theme::GAP);
        }
        ui::section_title(ui, here.label());
        ui::muted(ui, here.description());
        ui.add_space(theme::GAP);
        egui::ScrollArea::vertical()
            .id_salt(("settings-scroll", here.key()))
            .auto_shrink([false, false])
            .show(ui, |ui| match here {
                Section::General => self.general.ui(ui, cx),
                Section::Projects => self.projects.ui(&mut self.general, ui, cx),
                Section::Providers => self.providers.card(ui, cx, Part::Providers),
                Section::Routing => {
                    self.providers.card(ui, cx, Part::Routing);
                    self.labels_card(ui, cx);
                }
                Section::Models => self.models_card(ui, cx),
                Section::System => super::settings_system::system_card(ui, cx, &mut self.system),
                Section::Advanced => {
                    slots_card(ui, cx);
                    catalog_card(ui, cx);
                    self.raw_card(ui, cx);
                }
            });
    }

    /// Loads `/settings/routing` into `self.routing` and collects a finished save. False while there is nothing to draw.
    fn load_routing(&mut self, ui: &mut Ui, cx: &mut Cx) -> bool {
        let q = cx.get::<Value>(&keys::settings("routing"), "/settings/routing");
        if waiting(ui, &q, "Routage") {
            return false;
        }
        let Some(data) = &q.data else { return false };
        let r = self.routing.get_or_insert_with(|| {
            let form = Routing::from_json(data);
            RoutingUi {
                base: form.clone(),
                form,
                ..Default::default()
            }
        });
        if cx.action_state(ROUTING_ID) == ActionState::Done {
            if let Some(reply) = cx.actions.take_result(ROUTING_ID) {
                r.saved = saved_text(&reply);
                r.base = r.form.clone();
                cx.invalidate(&keys::settings("routing"));
            }
        }
        true
    }

    fn labels_card(&mut self, ui: &mut Ui, cx: &mut Cx) {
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
        section(ui, "Routage des tickets : labels vers flow", |ui| {
            ui::muted(
                ui,
                "Quel flow traite un ticket selon ses labels GitHub. La première règle qui correspond gagne.",
            );
            ui.add_space(4.0);
            if !self.load_routing(ui, cx) {
                return;
            }
            let Some(r) = self.routing.as_mut() else {
                return;
            };
            routing_form(ui, r, &flow_ids, &template_ids);
            let (save, cancel) = save_bar(ui, r.form != r.base, &state, &r.saved);
            if cancel {
                r.form = r.base.clone();
            }
            if save {
                r.saved.clear();
                cx.put(
                    ROUTING_ID,
                    "/settings/routing",
                    Some(r.form.to_json()),
                    None,
                );
            }
        });
    }

    /// Advanced: the routing as raw JSON (applied and saved in one go).
    fn raw_card(&mut self, ui: &mut Ui, cx: &mut Cx) {
        let state = cx.action_state(ROUTING_ID);
        section(ui, "Routage des tickets : JSON brut", |ui| {
            ui::muted(
                ui,
                "Pour les cas que le formulaire de « Routage » ne couvre pas. Remplace tout le routage des tickets.",
            );
            if !self.load_routing(ui, cx) {
                return;
            }
            let Some(r) = self.routing.as_mut() else {
                return;
            };
            if r.raw.is_empty() {
                r.raw = serde_json::to_string_pretty(&r.form.to_json()).unwrap_or_default();
            }
            ui.add(
                egui::TextEdit::multiline(&mut r.raw)
                    .code_editor()
                    .desired_rows(10)
                    .desired_width(f32::INFINITY),
            );
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(
                        state != ActionState::Pending,
                        egui::Button::new("Appliquer et enregistrer"),
                    )
                    .clicked()
                {
                    r.saved.clear();
                    match r.form.apply_raw(&r.raw) {
                        Ok(()) => {
                            r.raw_error.clear();
                            cx.put(
                                ROUTING_ID,
                                "/settings/routing",
                                Some(r.form.to_json()),
                                None,
                            );
                        }
                        Err(e) => r.raw_error = e,
                    }
                }
                if ui.button("Recharger depuis le formulaire").clicked() {
                    r.raw.clear();
                    r.raw_error.clear();
                }
                if !r.raw_error.is_empty() {
                    ui.colored_label(Tone::Danger.color(), &r.raw_error);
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
        section(ui, "Modèle par étape et par type de ticket", |ui| {
            ui::muted(
                ui,
                "« défaut » laisse le daemon choisir. La dernière colonne aide à jauger le coût d'une étape.",
            );
            if waiting(ui, &q, "Politique de modèles") {
                return;
            }
            let Some(s) = &q.data else { return };
            let m = self.models.get_or_insert_with(|| ModelsUi {
                models: s.models.clone(),
                base: s.models.clone(),
                ..Default::default()
            });
            if state == ActionState::Done {
                if let Some(reply) = cx.actions.take_result(MODELS_ID) {
                    m.saved = saved_text(&reply);
                    m.base = m.models.clone();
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
            hscroll(ui).id_salt("models-scroll").show(ui, |ui| {
                egui::Grid::new("models-grid").striped(true).show(ui, |ui| {
                    ui::muted(ui, "Étape");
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
            let dirty = forms::clean_models(&m.models) != forms::clean_models(&m.base);
            let (save, cancel) = save_bar(ui, dirty, &state, &m.saved);
            if cancel {
                m.models = m.base.clone();
            }
            if save {
                m.saved.clear();
                let body = serde_json::json!({ "models": forms::clean_models(&m.models) });
                cx.put(MODELS_ID, "/settings/models", Some(body), None);
            }
        });
    }
}

fn routing_form(ui: &mut Ui, r: &mut RoutingUi, flow_ids: &[String], template_ids: &[String]) {
    field(
        ui,
        "Niveau d'effort par défaut",
        "defaults.track",
        "Utilisé quand une règle ne précise pas le sien.",
        |ui| {
            let cur = r.form.track.clone();
            if let Some(v) = pick(ui, "rt-track", &cur, &strs(&TRACKS), "aucun") {
                r.form.track = v;
            }
        },
    );
    ui::muted(
        ui,
        "Cibles : un flow, son template, sa route et son niveau d'effort",
    );
    if r.form.repos.is_empty() {
        ui::muted(ui, "Aucune cible : ajoutez les flows connus du daemon.");
    } else {
        let mut remove = None;
        let names: Vec<String> = r.form.repos.keys().cloned().collect();
        hscroll(ui).id_salt("repos-scroll").show(ui, |ui| {
            egui::Grid::new("repos-grid").striped(true).show(ui, |ui| {
                for h in ["Cible", "Flow", "Template", "Route", "Effort", ""] {
                    ui::muted(ui, h);
                }
                ui.end_row();
                for name in &names {
                    ui.label(name);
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
                        ("track", strs(&TRACKS), "effort : défaut"),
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
    let mut shift: Option<(usize, isize)> = None;
    let known: Vec<String> = ROUTES.iter().map(|x| format!("aidp:{x}")).collect();
    let count = r.form.rules.len();
    for (i, rule) in r.form.rules.iter_mut().enumerate() {
        ui.group(|ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(format!("{}.", i + 1)).family(theme::bold_family()));
                ui.label("Envoyer vers");
                let cur = rule.service.clone();
                if let Some(v) = pick(ui, ("rule-svc", i), &cur, &targets, "cible…") {
                    rule.service = v;
                }
                if ui.add_enabled(i > 0, egui::Button::new("Monter")).clicked() {
                    shift = Some((i, -1));
                }
                if ui
                    .add_enabled(i + 1 < count, egui::Button::new("Descendre"))
                    .clicked()
                {
                    shift = Some((i, 1));
                }
                if ui.button("Retirer").clicked() {
                    remove = Some(i);
                }
            });
            field(
                ui,
                "Labels du ticket",
                "labels",
                "Le ticket doit porter un de ces labels (joker : pixel:*).",
                |ui| {
                    chips_text_ui(ui, ("rule-labels", i), &mut rule.labels, &known, "label");
                },
            );
            field(
                ui,
                "Mots-clés",
                "keywords",
                "Mots présents dans le titre ou la description.",
                |ui| {
                    chips_text_ui(ui, ("rule-kw", i), &mut rule.keywords, &[], "mot-clé");
                },
            );
            if !rule.others.is_empty() {
                let d: Vec<String> = rule
                    .others
                    .iter()
                    .map(|(k, v)| {
                        format!("{k}: {}", v.as_str().map_or(v.to_string(), String::from))
                    })
                    .collect();
                ui::muted(
                    ui,
                    &format!("Autres critères conservés : {}", d.join(" · ")),
                );
            }
        });
        ui.add_space(4.0);
    }
    if let Some(i) = remove {
        r.form.rules.remove(i);
    }
    if let Some((i, d)) = shift {
        move_item(&mut r.form.rules, i, d);
    }
    if ui.button("Ajouter une règle").clicked() {
        r.form.rules.push(RuleDraft {
            service: targets.first().cloned().unwrap_or_default(),
            ..Default::default()
        });
    }
    ui.add_space(theme::GAP);
}

fn slots_card(ui: &mut Ui, cx: &mut Cx) {
    let q = cx.get::<DispatcherState>(keys::DISPATCHER, "/dispatcher");
    section(ui, "Slots du dispatcher", |ui| {
        ui::muted(ui, "Exécutions simultanées autorisées (lecture seule).");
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

fn catalog_card(ui: &mut Ui, cx: &mut Cx) {
    let flows = cx.get::<List<CatalogFlow>>(CAT_FLOWS, "/catalog/flows");
    let templates = cx.get::<List<CatalogTemplate>>(CAT_TEMPLATES, "/catalog/templates");
    section(ui, "Catalogues", |ui| {
        let flows_col = |ui: &mut Ui| {
            ui.label(RichText::new("Flows").color(theme::get().ink_muted));
            if !waiting(ui, &flows, "Catalogue des flows") {
                for f in flows.data.iter().flat_map(|l| &l.0) {
                    let r = ui.label(f.name.as_deref().unwrap_or(&f.id));
                    if let Some(d) = &f.description {
                        r.on_hover_text(d);
                    }
                }
            }
        };
        let templates_col = |ui: &mut Ui| {
            ui.label(RichText::new("Templates").color(theme::get().ink_muted));
            if !waiting(ui, &templates, "Catalogue des templates") {
                for t in templates.data.iter().flat_map(|l| &l.0) {
                    ui.label(match t.stage_count {
                        Some(n) => format!("{} · {n} stages", t.id),
                        None => t.id.clone(),
                    });
                }
            }
        };
        if ui.available_width() < theme::BP_NARROW {
            flows_col(ui);
            templates_col(ui);
        } else {
            ui.columns(2, |cols| {
                flows_col(&mut cols[0]);
                templates_col(&mut cols[1]);
            });
        }
    });
}

/// Zone défilante horizontale ; sans barre quand elle démarre sous la zone visible (egui
/// ramène sinon sa barre dans le clip, interactive, alors que la zone est hors écran).
pub(super) fn hscroll(ui: &Ui) -> egui::ScrollArea {
    let a = egui::ScrollArea::horizontal();
    if ui.cursor().top() >= ui.clip_rect().bottom() {
        a.scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
    } else {
        a
    }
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
