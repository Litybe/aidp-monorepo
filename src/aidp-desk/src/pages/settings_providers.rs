//! Sections « Fournisseurs » and « Routage » (provider part) of the settings page (`/settings/providers`).
//! Drawing and daemon calls only; every rule of the form lives in `crate::providers`.
use super::settings::{pick, section, strs, ModelsSettings};
use super::settings_widgets::{chips_text_ui, field, save_bar};
use crate::actions::ActionState;
use crate::api::{client::ApiError, keys};
use crate::cx::Cx;
use crate::forms::{self, CatalogTemplate, CAT_TEMPLATES};
use crate::providers::{
    self as pv, EnvDraft, EnvFromDraft, Preview, PreviewDraft, ProviderDraft, ProviderInfo,
    ProvidersForm, ProvidersView, RuleDraft,
};
use crate::theme;
use crate::ui::{self, Tone};
use egui::{RichText, Ui};
use std::sync::Arc;

const SAVE_ID: &str = "settings:providers";
const PREVIEW_ID: &str = "settings:providers:preview";
const LIFT_PREFIX: &str = "settings:providers:lift:";
const WIDTH: f32 = 320.0;

/// Which half of the one providers form a section draws; both save the whole form.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Providers,
    Routing,
}

/// Known values offered by the chip lists.
#[derive(Default)]
struct Suggest {
    templates: Vec<String>,
    stages: Vec<String>,
}

impl Suggest {
    fn load(cx: &mut Cx) -> Suggest {
        let templates = cx
            .get::<crate::api::types::List<CatalogTemplate>>(CAT_TEMPLATES, "/catalog/templates")
            .data
            .map_or(vec![], |l| l.0.iter().map(|t| t.id.clone()).collect());
        let stages = cx
            .get::<ModelsSettings>(&keys::settings("models"), "/settings/models")
            .data
            .map_or(strs(&forms::STAGE_IDS), |m| {
                forms::stage_rows(&m.stages, &m.models)
            });
        Suggest { templates, stages }
    }
}

#[derive(Default)]
pub struct ProvidersUi {
    form: Option<ProvidersForm>,
    /// What the daemon last said, in form shape: the dirty check compares against it.
    base: ProvidersForm,
    seen: Option<Arc<ProvidersView>>,
    saved: String,
    /// Problems found before sending (same `path: message` shape as the daemon's).
    local_errors: Vec<String>,
    new_id: String,
    new_runner: String,
    /// « Lever la pause » calls in flight (provider ids).
    lifting: Vec<String>,
    preview: PreviewDraft,
    result: Option<Preview>,
}

fn danger(ui: &mut Ui, text: &str) {
    ui.colored_label(Tone::Danger.color(), text);
}

fn warn(ui: &mut Ui, text: &str) {
    ui.colored_label(Tone::Warn.color(), text);
}

fn text_edit(ui: &mut Ui, text: &mut String, hint: &str, width: f32) {
    ui.add(
        egui::TextEdit::singleline(text)
            .hint_text(hint)
            .desired_width(width),
    );
}

/// A chain (ordered provider ids) as chips, with the unknown ids called out.
fn chain_edit(
    ui: &mut Ui,
    salt: impl std::hash::Hash,
    text: &mut String,
    hint: &str,
    known: &[String],
) {
    chips_text_ui(ui, salt, text, known, hint);
    let unknown = pv::unknown_ids(text, known);
    if !unknown.is_empty() {
        warn(ui, &format!("fournisseur inconnu : {}", unknown.join(", ")));
    }
}

impl ProvidersUi {
    /// Unsaved edits in the providers form (both parts share it).
    pub fn dirty(&self) -> bool {
        self.form.as_ref().is_some_and(|f| *f != self.base)
    }

    pub fn card(&mut self, ui: &mut Ui, cx: &mut Cx, part: Part) {
        let sugg = if part == Part::Routing {
            Suggest::load(cx)
        } else {
            Suggest::default()
        };
        let q = cx.get::<ProvidersView>(&keys::settings("providers"), "/settings/providers");
        let save_state = cx.action_state(SAVE_ID);
        let preview_state = cx.action_state(PREVIEW_ID);
        let title = match part {
            Part::Providers => "Fournisseurs LLM",
            Part::Routing => "Règles de choix du fournisseur",
        };
        section(ui, title, |ui| {
            let Some(view) = q.data.clone() else {
                match &q.error {
                    // Older daemon: no such route.
                    Some(e) if e.is_not_found() => ui::muted(
                        ui,
                        "Le daemon ne gère pas encore les fournisseurs (mise à jour requise)",
                    ),
                    // Includes 409 (config.json unreadable): the message, and no form to save over it.
                    Some(e) => danger(ui, &e.to_string()),
                    None => ui::muted(ui, "Chargement…"),
                }
                return;
            };
            self.sync(&view, cx, &save_state, &preview_state);
            let mut form = self.form.take().unwrap_or_default();
            self.body(
                ui,
                cx,
                &view,
                &mut form,
                &save_state,
                &preview_state,
                part,
                &sugg,
            );
            self.form = Some(form);
        });
    }

    /// Seeds the form from the daemon (first load, or a fresher answer while nothing is edited) and
    /// collects the finished calls.
    fn sync(
        &mut self,
        view: &Arc<ProvidersView>,
        cx: &mut Cx,
        save_state: &ActionState,
        preview_state: &ActionState,
    ) {
        let fresh = self.seen.as_ref().is_none_or(|s| !Arc::ptr_eq(s, view));
        if self.form.is_none() || (fresh && self.form.as_ref() == Some(&self.base)) {
            self.base = ProvidersForm::from_view(view);
            self.form = Some(self.base.clone());
        }
        if fresh {
            self.seen = Some(view.clone());
        }
        if *save_state == ActionState::Done {
            if let Some(reply) = cx.actions.take_result(SAVE_ID) {
                if let Ok(v) = serde_json::from_value::<ProvidersView>(reply) {
                    self.base = ProvidersForm::from_view(&v);
                    self.form = Some(self.base.clone());
                }
                self.saved = "Enregistré.".into();
                cx.invalidate(&keys::settings("providers"));
            }
        }
        if *preview_state == ActionState::Done {
            if let Some(reply) = cx.actions.take_result(PREVIEW_ID) {
                self.result = serde_json::from_value(reply).ok();
            }
        }
        let mut still = Vec::new();
        for id in std::mem::take(&mut self.lifting) {
            match cx.action_state(&format!("{LIFT_PREFIX}{id}")) {
                ActionState::Done => {
                    cx.actions.take_result(&format!("{LIFT_PREFIX}{id}"));
                    cx.invalidate(&keys::settings("providers"));
                }
                ActionState::Pending => still.push(id),
                _ => {}
            }
        }
        self.lifting = still;
    }

    #[allow(clippy::too_many_arguments)]
    fn body(
        &mut self,
        ui: &mut Ui,
        cx: &mut Cx,
        view: &ProvidersView,
        form: &mut ProvidersForm,
        save_state: &ActionState,
        preview_state: &ActionState,
        part: Part,
        sugg: &Suggest,
    ) {
        let mut errors: Vec<String> = match save_state {
            ActionState::Failed(ApiError::Http { errors, .. }) => errors.clone(),
            _ => vec![],
        };
        errors.extend(self.local_errors.iter().cloned());
        let ids = form.ids();

        ui::muted(
            ui,
            match part {
                Part::Providers => "Les LLM que le daemon peut appeler, et celui utilisé par défaut.",
                Part::Routing => "Dans quel ordre essayer les fournisseurs selon la demande (distinct du routage des tickets vers les flows).",
            },
        );
        ui.add_space(theme::GAP);

        if part == Part::Providers {
            // 1. Fournisseurs
            ui::section_label(ui, "Fournisseurs");
            if !view.secrets_writable {
                warn(
                ui,
                "Clés, programme, arguments, variables et fournisseurs en lecture seule : modifiables uniquement depuis le PC du daemon.",
            );
            }
            for e in pv::errors_at(&errors, "providers") {
                danger(ui, &e);
            }
            let mut remove = None;
            for i in 0..form.providers.len() {
                let info = view.provider(&form.providers[i].id);
                let out = provider_block(
                    ui,
                    &mut form.providers[i],
                    info,
                    view,
                    &errors,
                    crate::format::now_ms(),
                );
                if out.remove {
                    remove = Some(i);
                }
                if out.lift {
                    let id = form.providers[i].id.clone();
                    let action = format!("{LIFT_PREFIX}{id}");
                    cx.delete(
                        &action,
                        &format!("/settings/providers/{id}/cooldown"),
                        None,
                        Some("Pause levée"),
                    );
                    self.lifting.push(id);
                }
            }
            if let Some(i) = remove {
                form.remove_provider(i);
            }
            if view.secrets_writable {
                ui.horizontal(|ui| {
                    text_edit(
                        ui,
                        &mut self.new_id,
                        "identifiant du nouveau fournisseur",
                        220.0,
                    );
                    let cur = self.new_runner.clone();
                    if let Some(v) =
                        pick(ui, "pv-new-runner", &cur, &view.runners, "runner : choisir")
                    {
                        self.new_runner = v;
                    }
                    let check = pv::valid_new_id(&self.new_id, &ids);
                    let ok = check.is_ok() && !self.new_runner.is_empty();
                    if ui
                        .add_enabled(ok, egui::Button::new("Ajouter un fournisseur"))
                        .clicked()
                        && form.add_provider(&self.new_id, &self.new_runner)
                    {
                        self.new_id.clear();
                    }
                    if let (false, Err(why)) = (self.new_id.trim().is_empty(), check) {
                        warn(ui, &why);
                    }
                });
            }
            ui.add_space(theme::GAP);

            // 2. Fournisseur par défaut
            ui.horizontal(|ui| {
                ui.label("Fournisseur par défaut");
                let shown = match form.default.as_str() {
                    "" => "(claude)".to_string(),
                    pv::AUTO => "auto : choisi par la matrice".to_string(),
                    id => id.to_string(),
                };
                egui::ComboBox::from_id_salt("pv-default")
                    .selected_text(shown)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut form.default, String::new(), "(claude)");
                        for id in &ids {
                            ui.selectable_value(&mut form.default, id.clone(), id);
                        }
                        ui.selectable_value(
                            &mut form.default,
                            pv::AUTO.to_string(),
                            "auto : choisi par la matrice",
                        );
                    });
                for e in pv::errors_at(&errors, "default") {
                    danger(ui, &e);
                }
            });
            ui.add_space(theme::GAP);
        }
        if part == Part::Routing {
            // 3. Matrice de routage
            ui::section_label(ui, "Matrice de routage");
            ui::muted(
            ui,
            "Une chaîne est l'ordre dans lequel les fournisseurs sont essayés. La première règle dont toutes les conditions correspondent gagne; une condition vide est ignorée.",
        );
            field(
                ui,
                "Chaîne par défaut",
                "routing.default",
                "Utilisée quand aucune règle ne correspond.",
                |ui| {
                    chain_edit(
                        ui,
                        "rt-default",
                        &mut form.route_default,
                        "fournisseur…",
                        &ids,
                    )
                },
            );
            for e in pv::errors_at(&errors, "routing.default") {
                danger(ui, &e);
            }
            let mut remove = None;
            let mut shift: Option<(usize, isize)> = None;
            let count = form.rules.len();
            for (i, r) in form.rules.iter_mut().enumerate() {
                rule_block(
                    ui,
                    i,
                    count,
                    r,
                    &ids,
                    sugg,
                    view,
                    &errors,
                    &mut remove,
                    &mut shift,
                );
            }
            if let Some(i) = remove {
                form.rules.remove(i);
            }
            if let Some((i, d)) = shift {
                form.move_rule(i, d);
            }
            if ui.button("Ajouter une règle").clicked() {
                form.rules.push(RuleDraft {
                    use_: form.route_default.clone(),
                    ..Default::default()
                });
            }
            ui.add_space(4.0);
            field(
                ui,
                "Seuil d'utilisation Claude (abonnement)",
                "routing.maxUtilization",
                "Au-delà de ce taux, Claude est considéré comme indisponible.",
                |ui| {
                    ui.horizontal(|ui| {
                        text_edit(ui, &mut form.max_utilization, "95", 60.0);
                        ui.label("%");
                    });
                },
            );
            field(
                ui,
                "Pause après limite",
                "routing.cooldownMinutes",
                "Durée pendant laquelle un fournisseur ayant atteint sa limite est évité.",
                |ui| {
                    ui.horizontal(|ui| {
                        text_edit(ui, &mut form.cooldown_minutes, "30", 60.0);
                        ui.label("min");
                    });
                },
            );
            for p in ["routing.maxUtilization", "routing.cooldownMinutes"] {
                for e in pv::errors_at(&errors, p) {
                    danger(ui, &format!("{p} : {e}"));
                }
            }
            ui.add_space(theme::GAP);
        }
        // 4. Enregistrer
        let dirty = *form != self.base;
        let (save, cancel) = save_bar(ui, dirty, save_state, &self.saved);
        if save {
            self.saved.clear();
            self.local_errors.clear();
            let unknown = form.unknown_chain_ids();
            if !unknown.is_empty() {
                self.local_errors = unknown
                    .into_iter()
                    .map(|(path, ids)| format!("{path}: fournisseur inconnu : {}", ids.join(", ")))
                    .collect();
            } else {
                match form.to_body(view.secrets_writable) {
                    Ok(body) => cx.put(SAVE_ID, "/settings/providers", Some(body), None),
                    Err(es) => {
                        self.local_errors = es
                            .into_iter()
                            .map(|e| format!("{}: {}", e.path, e.message))
                            .collect();
                    }
                }
            }
        }
        if cancel {
            *form = self.base.clone();
            self.local_errors.clear();
        }
        for e in &self.local_errors {
            danger(ui, e);
        }
        ui.add_space(theme::GAP);

        // 5. Aperçu
        if part == Part::Providers {
            self.preview_ui(ui, cx, view, dirty, preview_state);
        }
    }

    fn preview_ui(
        &mut self,
        ui: &mut Ui,
        cx: &mut Cx,
        view: &ProvidersView,
        dirty: bool,
        state: &ActionState,
    ) {
        ui::section_label(ui, "Aperçu du routage");
        ui::muted(
            ui,
            "Teste la configuration enregistrée sur le daemon, pas les modifications non enregistrées.",
        );
        if dirty {
            warn(
                ui,
                "Des modifications ne sont pas enregistrées : elles ne sont pas testées.",
            );
        }
        let d = &mut self.preview;
        ui.horizontal_wrapped(|ui| {
            ui.label("Rôle");
            if let Some(v) = pick(ui, "pv-role", &d.role, &strs(&pv::ROLES), "aucun") {
                d.role = v;
            }
            ui.label("Tier");
            if let Some(v) = pick(ui, "pv-tier", &d.model, &view.tiers, "aucun") {
                d.model = v;
            }
            ui.label("Nature");
            if let Some(v) = pick(ui, "pv-kind", &d.kind, &strs(&pv::KINDS), "aucune") {
                d.kind = v;
            }
            text_edit(ui, &mut d.template, "template", 140.0);
            text_edit(ui, &mut d.stage, "stage", 120.0);
        });
        ui.add(
            egui::TextEdit::multiline(&mut d.prompt)
                .hint_text("prompt d'exemple (sa longueur compte pour les conditions min/max)")
                .desired_rows(2)
                .desired_width(f32::INFINITY),
        );
        ui.horizontal(|ui| {
            let pending = *state == ActionState::Pending;
            if ui
                .add_enabled(!pending, egui::Button::new("Tester"))
                .clicked()
            {
                self.result = None;
                cx.post(
                    PREVIEW_ID,
                    "/settings/providers/route-preview",
                    Some(d.to_body()),
                    None,
                );
            }
            if let ActionState::Failed(e) = state {
                danger(ui, &e.to_string());
            }
        });
        let Some(p) = &self.result else { return };
        ui.add_space(4.0);
        ui.label(format!(
            "Règle : {}",
            p.rule
                .as_deref()
                .map_or("aucune (chaîne par défaut)".to_string(), String::from)
        ));
        ui.label(format!(
            "Chaîne : {}",
            if p.chain.is_empty() {
                "—".to_string()
            } else {
                p.chain.join(" → ")
            }
        ));
        for a in &p.availability {
            ui.horizontal(|ui| {
                ui::pill(
                    ui,
                    if a.available {
                        "disponible"
                    } else {
                        "indisponible"
                    },
                    if a.available { Tone::Ok } else { Tone::Danger },
                );
                ui.label(&a.provider);
                if let Some(r) = a.reason.as_deref().filter(|r| !r.is_empty()) {
                    ui::muted(ui, r);
                }
            });
        }
        match (&p.chosen, p.none_available) {
            (Some(c), false) => {
                ui.label(RichText::new(format!("Choisi : {c}")).family(theme::bold_family()));
            }
            _ => danger(ui, "Aucun fournisseur disponible."),
        }
    }
}

#[derive(Default)]
struct BlockOut {
    remove: bool,
    lift: bool,
}

fn provider_block(
    ui: &mut Ui,
    p: &mut ProviderDraft,
    info: Option<&ProviderInfo>,
    view: &ProvidersView,
    errors: &[String],
    now: f64,
) -> BlockOut {
    let mut out = BlockOut::default();
    let id = p.id.clone();
    let base = format!("providers.{id}");
    ui.group(|ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(&id).family(theme::bold_family()));
            if id == pv::CLAUDE {
                ui::muted(ui, "runner : claude");
            } else {
                let cur = p.runner.clone();
                if let Some(v) = pick(
                    ui,
                    ("pv-runner", &id),
                    &cur,
                    &view.runners,
                    "runner : aucun",
                ) {
                    p.runner = v;
                }
            }
            if let Some(i) = info {
                if i.found {
                    let v = i
                        .version
                        .as_deref()
                        .map_or(String::new(), |v| format!(" {v}"));
                    ui::pill(ui, &format!("programme trouvé{v}"), Tone::Ok);
                } else {
                    ui::pill(ui, "programme introuvable", Tone::Warn);
                }
                if i.on_subscription {
                    ui::pill(ui, "abonnement", Tone::Accent);
                }
                if let Some(until) = i.cooldown_until.as_deref() {
                    let when =
                        crate::format::parse_rfc3339(until).map_or(until.to_string(), |ms| {
                            format!(
                                "{} ({})",
                                crate::format::datetime(ms),
                                crate::format::relative(ms, now)
                            )
                        });
                    ui::pill(ui, &format!("en pause jusqu'à {when}"), Tone::Warn);
                    if ui::confirm_button(ui, &format!("lift:{id}"), "Lever la pause", Tone::Warn) {
                        out.lift = true;
                    }
                } else if let Some(r) = i.unavailable_reason.as_deref() {
                    ui::muted(ui, r);
                }
            } else {
                ui::muted(ui, "nouveau : état connu après l'enregistrement");
            }
            if !p.builtin && view.secrets_writable && ui.button("Retirer").clicked() {
                out.remove = true;
            }
        });
        egui::Grid::new(("pv-grid", &id))
            .num_columns(2)
            .show(ui, |ui| {
                ui::muted(ui, "Programme");
                ui.add_enabled_ui(view.secrets_writable, |ui| {
                    text_edit(ui, &mut p.program, "(par défaut selon le runner)", WIDTH);
                });
                ui.end_row();
                ui::muted(ui, "Arguments");
                ui.add_enabled_ui(view.secrets_writable, |ui| {
                    text_edit(
                        ui,
                        &mut p.args,
                        "séparés par des espaces ou des virgules",
                        WIDTH,
                    );
                });
                ui.end_row();
                for tier in &view.tiers {
                    ui::muted(ui, &format!("Modèle {}", crate::forms::tier_label(tier)));
                    let hint = match crate::forms::claude_alias(tier) {
                        Some(a) if p.builtin && p.runner == "claude" => a,
                        _ => "non mappé",
                    };
                    let mut cur = p.models.get(tier).cloned().unwrap_or_default();
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut cur)
                                .hint_text(hint)
                                .desired_width(WIDTH),
                        )
                        .changed()
                    {
                        if cur.is_empty() {
                            p.models.remove(tier);
                        } else {
                            p.models.insert(tier.clone(), cur);
                        }
                    }
                    ui.end_row();
                }
            });
        for (path, msg) in pv::errors_under(errors, &base) {
            if !path.starts_with(&format!("{base}.env.")) && !path.starts_with(&format!("{base}.envFrom.")) {
                danger(ui, &format!("{path} : {msg}"));
            }
        }
        ui::muted(ui, "Variables d'environnement");
        let mut rm = None;
        egui::Grid::new(("pv-env", &id))
            .num_columns(3)
            .show(ui, |ui| {
                for (k, e) in p.env.iter_mut().enumerate() {
                    if e.existing {
                        ui.label(&e.name);
                    } else {
                        text_edit(ui, &mut e.name, "NOM", 200.0);
                    }
                    let secret = e.secret || (!e.existing && pv::looks_secret(&e.name));
                    let writable = view.secrets_writable;
                    let hint = if secret && e.set && e.value.is_empty() {
                        "définie"
                    } else {
                        "valeur"
                    };
                    ui.add_enabled(
                        writable,
                        egui::TextEdit::singleline(&mut e.value)
                            .password(secret)
                            .hint_text(hint)
                            .desired_width(WIDTH),
                    )
                    .on_disabled_hover_text(
                        "saisie des clés possible uniquement depuis le PC du daemon",
                    );
                    ui.horizontal(|ui| {
                        if view.secrets_writable && ui.button("Retirer").clicked() {
                            rm = Some(k);
                        }
                        for m in pv::errors_at(errors, &format!("{base}.env.{}", e.name)) {
                            danger(ui, &m);
                        }
                    });
                    ui.end_row();
                }
            });
        if let Some(k) = rm {
            p.env.remove(k);
        }
        if view.secrets_writable && ui.button("Ajouter une variable").clicked() {
            p.env.push(EnvDraft::default());
        }
        ui::muted(ui, "Variables lues dans l'environnement du daemon");
        ui::muted(
            ui,
            "Les jetons se lisent dans une variable d'environnement du daemon : indiquez son nom, jamais sa valeur.",
        );
        let mut rm_from = None;
        egui::Grid::new(("pv-env-from", &id))
            .num_columns(3)
            .show(ui, |ui| {
                for (k, l) in p.env_from.iter_mut().enumerate() {
                    ui.add_enabled_ui(view.secrets_writable, |ui| {
                        text_edit(ui, &mut l.name, "ANTHROPIC_AUTH_TOKEN", 200.0);
                    });
                    ui.horizontal(|ui| {
                        let source = egui::TextEdit::singleline(&mut l.source)
                            .hint_text("FREE_LLM_KEY")
                            .desired_width(WIDTH);
                        if ui.add_enabled(view.secrets_writable, source).changed() {
                            l.defined = false;
                        }
                        if view.secrets_writable && !l.source.trim().is_empty() {
                            ui::muted(
                                ui,
                                if l.defined {
                                    "définie dans le daemon"
                                } else {
                                    "non définie dans le daemon"
                                },
                            );
                        }
                    });
                    ui.horizontal(|ui| {
                        if view.secrets_writable && ui.button("Retirer").clicked() {
                            rm_from = Some(k);
                        }
                        for m in pv::errors_at(errors, &format!("{base}.envFrom.{}", l.name)) {
                            danger(ui, &m);
                        }
                    });
                    ui.end_row();
                }
            });
        if let Some(k) = rm_from {
            p.env_from.remove(k);
        }
        if view.secrets_writable && ui.button("Ajouter une variable du daemon").clicked() {
            p.env_from.push(EnvFromDraft::default());
        }
    });
    ui.add_space(4.0);
    out
}

#[allow(clippy::too_many_arguments)]
fn rule_block(
    ui: &mut Ui,
    i: usize,
    count: usize,
    r: &mut RuleDraft,
    known: &[String],
    sugg: &Suggest,
    view: &ProvidersView,
    errors: &[String],
    remove: &mut Option<usize>,
    shift: &mut Option<(usize, isize)>,
) {
    ui.group(|ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("{}.", i + 1)).family(theme::bold_family()));
            text_edit(ui, &mut r.name, "nom de la règle", 220.0);
            if ui.add_enabled(i > 0, egui::Button::new("Monter")).clicked() {
                *shift = Some((i, -1));
            }
            if ui
                .add_enabled(i + 1 < count, egui::Button::new("Descendre"))
                .clicked()
            {
                *shift = Some((i, 1));
            }
            if ui.button("Retirer").clicked() {
                *remove = Some(i);
            }
        });
        let roles = strs(&pv::ROLES);
        let kinds = strs(&pv::KINDS);
        let none: [String; 0] = [];
        for (label, key, help, text, list, hint) in [
            (
                "Rôles",
                "roles",
                "Rôle de l'agent qui demande.",
                &mut r.roles,
                &roles[..],
                "rôle",
            ),
            (
                "Niveaux de modèle",
                "tiers",
                "Niveau demandé (low à fabulous).",
                &mut r.tiers,
                &view.tiers[..],
                "niveau",
            ),
            (
                "Natures",
                "kinds",
                "Type d'appel : étape, session, délégation.",
                &mut r.kinds,
                &kinds[..],
                "nature",
            ),
            (
                "Templates",
                "templates",
                "Pipelines concernés.",
                &mut r.templates,
                &sugg.templates[..],
                "template",
            ),
            (
                "Étapes",
                "stages",
                "Étapes de pipeline concernées.",
                &mut r.stages,
                &sugg.stages[..],
                "étape",
            ),
            (
                "Mots-clés",
                "keywords",
                "Mots présents dans le prompt.",
                &mut r.keywords,
                &none[..],
                "mot-clé",
            ),
        ] {
            field(ui, label, key, help, |ui| {
                chips_text_ui(ui, ("pv-rule", i, key), text, list, hint);
            });
        }
        field(
            ui,
            "Taille du prompt",
            "minChars / maxChars",
            "Longueur du prompt en caractères; vide : pas de borne.",
            |ui| {
                ui.horizontal(|ui| {
                    text_edit(ui, &mut r.min_chars, "min", 80.0);
                    ui.label("à");
                    text_edit(ui, &mut r.max_chars, "max", 80.0);
                    ui.label("caractères");
                });
            },
        );
        field(
            ui,
            "Fournisseurs à essayer (dans l'ordre)",
            "use",
            "La chaîne utilisée quand cette règle correspond.",
            |ui| chain_edit(ui, ("pv-rule-use", i), &mut r.use_, "fournisseur…", known),
        );
        for (path, msg) in pv::errors_under(errors, &format!("routing.rules.{i}")) {
            danger(ui, &format!("{path} : {msg}"));
        }
    });
    ui.add_space(4.0);
}
