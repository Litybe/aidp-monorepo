//! Section « Général » (connexion, notifications, démarrage du daemon, sessions) and the shared
//! `/settings/general` draft that « Projets » also edits (vault, dossier de clones, racines autorisées).
use super::settings::{saved_text, section, waiting};
use super::settings_widgets::{chips_ui, field, save_bar, warn_label};
use crate::actions::ActionState;
use crate::api::{client::ApiError, keys};
use crate::cx::Cx;
use crate::settings_form::{
    env_var, general_put_body, needs_restart, GeneralDraft, K_AUTO_CLOSE, K_CHAIN, K_ORIGINS,
    K_PARALLEL, K_PERM, K_UTIL, PERMISSION_MODES,
};
use crate::ui::{self, Tone};
use egui::Ui;
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::Arc;

const GENERAL_ID: &str = "settings:general";
const GENERAL_PATH: &str = "/settings/general";
static NULL: Value = Value::Null;

#[derive(Default)]
pub struct GeneralUi {
    base: GeneralDraft,
    draft: GeneralDraft,
    seen: Option<Arc<Value>>,
    loaded: bool,
    saved: String,
    reload: bool,
    pub url: String,
    token: String,
    remember: bool,
}

/// What the daemon says about the fields: env overrides, restart keys, defaults, validation issues.
pub struct Meta<'a> {
    env: &'a Value,
    restart: &'a Value,
    defaults: &'a Value,
    effective: &'a Value,
    issues: BTreeMap<String, String>,
}

impl Meta<'_> {
    fn of<'a>(data: &'a Value, issues: BTreeMap<String, String>) -> Meta<'a> {
        let g = |k: &str| data.get(k).unwrap_or(&NULL);
        Meta {
            env: g("env"),
            restart: g("restart"),
            defaults: g("defaults"),
            effective: g("effective"),
            issues,
        }
    }

    /// The number shown while the field is unset: the effective value when an env var forces it, else the default.
    fn shown_default(&self, key: &str) -> Option<f64> {
        let src = if env_var(self.env, key).is_some() {
            self.effective
        } else {
            self.defaults
        };
        key.split('.').try_fold(src, |c, k| c.get(k))?.as_f64()
    }

    fn effective_text(&self, key: &str) -> String {
        key.split('.')
            .try_fold(self.effective, |c, k| c.get(k))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string()
    }
}

/// One field with its badges (env override, restart, validation issue); `add(ui, enabled)` draws the control.
pub fn general_field(
    ui: &mut Ui,
    m: &Meta,
    key: &str,
    label: &str,
    help: &str,
    add: impl FnOnce(&mut Ui, bool),
) {
    let var = env_var(m.env, key);
    field(ui, label, key, help, |ui| {
        add(ui, var.is_none());
        if let Some(v) = var {
            ui::muted(ui, &format!("défini par la variable {v}"));
        }
        if needs_restart(m.restart, key) {
            warn_label(ui, "redémarrage du daemon requis pour appliquer");
        }
        if let Some(i) = m.issues.get(key) {
            ui.colored_label(Tone::Danger.color(), i);
        }
    });
}

/// A path / text field; an empty text means « défaut ».
pub fn text_field(ui: &mut Ui, m: &Meta, key: &str, label: &str, help: &str, s: &mut String) {
    general_field(ui, m, key, label, help, |ui, enabled| {
        ui.add_enabled(
            enabled,
            egui::TextEdit::singleline(s)
                .hint_text(m.effective_text(key))
                .desired_width(ui.available_width().min(480.0)),
        );
    });
}

/// A path list as chips.
#[allow(clippy::too_many_arguments)]
pub fn list_field(
    ui: &mut Ui,
    m: &Meta,
    key: &str,
    label: &str,
    help: &str,
    l: &mut Vec<String>,
    hint: &str,
) {
    general_field(ui, m, key, label, help, |ui, enabled| {
        chips_ui(ui, key, l, &[], enabled, hint);
    });
}

#[allow(clippy::too_many_arguments)]
fn number_field(
    ui: &mut Ui,
    m: &Meta,
    key: &str,
    label: &str,
    help: &str,
    val: &mut Option<u32>,
    scale: f64,
    range: std::ops::RangeInclusive<u32>,
    suffix: &str,
) {
    general_field(ui, m, key, label, help, |ui, enabled| {
        let default = m
            .shown_default(key)
            .map_or(*range.start(), |d| (d * scale).round() as u32);
        let mut n = val.unwrap_or(default);
        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    enabled,
                    egui::DragValue::new(&mut n).range(range).suffix(suffix),
                )
                .changed()
            {
                *val = Some(n);
            }
            if val.is_some() && enabled {
                if ui::ghost_button(ui, "Rétablir le défaut").clicked() {
                    *val = None;
                }
            } else if val.is_none() {
                ui::muted(ui, "valeur par défaut");
            }
        });
    });
}

impl GeneralUi {
    pub fn new(url: String) -> Self {
        GeneralUi {
            url,
            ..Default::default()
        }
    }

    pub fn dirty(&self) -> bool {
        self.draft != self.base
    }

    pub fn discard(&mut self) {
        self.draft = self.base.clone();
    }

    /// Loads `GET /settings/general`, seeds the draft and collects a finished save. `None` while there is nothing to draw.
    pub fn load(&mut self, ui: &mut Ui, cx: &mut Cx) -> Option<Arc<Value>> {
        let q = cx.get::<Value>(&keys::settings("general"), GENERAL_PATH);
        let Some(data) = q.data.clone() else {
            waiting(ui, &q, "Réglages généraux");
            return None;
        };
        let fresh = self.seen.as_ref().is_none_or(|s| !Arc::ptr_eq(s, &data));
        if !self.loaded || (fresh && !self.dirty()) {
            self.base = GeneralDraft::from_values(data.get("values").unwrap_or(&NULL));
            self.draft = self.base.clone();
            self.loaded = true;
        }
        if fresh {
            self.seen = Some(data.clone());
        }
        if cx.action_state(GENERAL_ID) == ActionState::Done {
            if let Some(reply) = cx.actions.take_result(GENERAL_ID) {
                self.base = GeneralDraft::from_values(reply.get("values").unwrap_or(&NULL));
                self.draft = self.base.clone();
                self.reload |= reply.get("reloadRequired").and_then(Value::as_bool) == Some(true);
                self.saved = saved_text(&reply);
                cx.invalidate(&keys::settings("general"));
            }
        }
        Some(data)
    }

    pub fn meta<'a>(&self, data: &'a Value, cx: &Cx) -> Meta<'a> {
        let issues = match cx.action_state(GENERAL_ID) {
            ActionState::Failed(ApiError::Http { errors, .. }) => {
                super::settings_system::field_issues(&errors)
            }
            _ => BTreeMap::new(),
        };
        Meta::of(data, issues)
    }

    /// Bottom bar shared by « Général » and « Projets » (one draft, one PUT of the changed fields).
    pub fn bar(&mut self, ui: &mut Ui, cx: &mut Cx) {
        if self.reload {
            warn_label(
                ui,
                "Redémarrage du daemon requis pour appliquer ces réglages.",
            );
        }
        let state = cx.action_state(GENERAL_ID);
        let (save, cancel) = save_bar(ui, self.dirty(), &state, &self.saved);
        if cancel {
            self.discard();
        }
        if save {
            if let Some(body) = general_put_body(&self.base, &self.draft) {
                self.saved.clear();
                cx.put(GENERAL_ID, GENERAL_PATH, Some(body), None);
            }
        }
    }

    pub fn ui(&mut self, ui: &mut Ui, cx: &mut Cx) {
        section(ui, "Connexion au daemon", |ui| self.connection(ui, cx));
        section(ui, "Notifications Windows", |ui| notifications(ui, cx));
        section(ui, "Affichage des sessions", |ui| session_display(ui, cx));
        let Some(data) = self.load(ui, cx) else {
            return;
        };
        let m = self.meta(&data, cx);
        let d = &mut self.draft;
        section(ui, "Démarrage du daemon", |ui| {
            list_field(
                ui,
                &m,
                K_ORIGINS,
                "Origines web autorisées",
                "Sites qui peuvent appeler le daemon depuis un navigateur (ex. http://localhost:5173).",
                &mut d.allowed_origins,
                "http://…",
            );
            number_field(
                ui,
                &m,
                K_CHAIN,
                "Profondeur maximale d'une chaîne",
                "Combien de flows peuvent s'enchaîner à la suite les uns des autres.",
                &mut d.max_chain_depth,
                1.0,
                1..=10,
                "",
            );
            number_field(
                ui,
                &m,
                K_UTIL,
                "Plafond d'utilisation des automatisations",
                "Les automatisations s'arrêtent quand l'abonnement dépasse ce taux.",
                &mut d.max_utilization_pct,
                100.0,
                10..=100,
                " %",
            );
        });
        section(ui, "Sessions", |ui| {
            general_field(
                ui,
                &m,
                K_AUTO_CLOSE,
                "Fermeture automatique",
                "Ce que devient une session terminée quand la demande ne le précise pas.",
                |ui, enabled| {
                    let label = match d.auto_close {
                        None => "Règle par défaut",
                        Some(true) => "Toujours fermer",
                        Some(false) => "Ne jamais fermer",
                    };
                    ui.add_enabled_ui(enabled, |ui| {
                        egui::ComboBox::from_id_salt("general-auto-close")
                            .selected_text(label)
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut d.auto_close, None, "Règle par défaut");
                                ui.selectable_value(
                                    &mut d.auto_close,
                                    Some(true),
                                    "Toujours fermer",
                                );
                                ui.selectable_value(
                                    &mut d.auto_close,
                                    Some(false),
                                    "Ne jamais fermer",
                                );
                            });
                    });
                    if enabled {
                        ui::muted(ui, "Règle par défaut : les sessions de l'interface restent ouvertes, les autres se ferment.");
                    }
                },
            );
            number_field(
                ui,
                &m,
                K_PARALLEL,
                "Étapes en parallèle",
                "Étapes d'un pipeline lancées en même temps si le pipeline ne fixe pas sa propre limite.",
                &mut d.max_parallel,
                1.0,
                1..=16,
                "",
            );
            general_field(
                ui,
                &m,
                K_PERM,
                "Mode de permission des nouvelles conversations",
                "Valeur proposée par défaut dans Studio et Desk.",
                |ui, enabled| {
                    let cur = d.permission_mode.clone();
                    let name = |id: &'static str| -> &'static str {
                        PERMISSION_MODES
                            .iter()
                            .find(|(k, _)| *k == id)
                            .map_or(id, |(_, l)| *l)
                    };
                    ui.add_enabled_ui(enabled, |ui| {
                        egui::ComboBox::from_id_salt("general-perm")
                            .selected_text(name(match cur.as_deref() {
                                Some(c) => PERMISSION_MODES
                                    .iter()
                                    .find(|(k, _)| *k == c)
                                    .map_or("", |(k, _)| *k),
                                None => "default",
                            }))
                            .show_ui(ui, |ui| {
                                for (id, label) in PERMISSION_MODES {
                                    if ui
                                        .selectable_label(cur.as_deref() == Some(id), label)
                                        .clicked()
                                    {
                                        d.permission_mode = Some(id.to_string());
                                    }
                                }
                            });
                    });
                    if d.permission_mode.is_some()
                        && enabled
                        && ui::ghost_button(ui, "Rétablir le défaut").clicked()
                    {
                        d.permission_mode = None;
                    }
                },
            );
        });
        self.bar(ui, cx);
    }

    fn connection(&mut self, ui: &mut Ui, cx: &mut Cx) {
        ui::muted(ui, "Adresse du daemon AIDP et jeton d'accès de ce poste.");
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
    }
}

fn notifications(ui: &mut Ui, cx: &mut Cx) {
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
}

/// Default view of session tabs and readability of the graphic view (prefs `session_view`, `graphic_*`).
fn session_display(ui: &mut Ui, cx: &mut Cx) {
    use crate::pages::terminal::{
        readability, View, PREF_FONT, PREF_SOFT, PREF_SPACING, PREF_VIEW,
    };
    let mut view = View::from_pref(cx.prefs().get(PREF_VIEW));
    let before = view;
    ui.horizontal(|ui| {
        ui.label("Vue par défaut");
        egui::ComboBox::from_id_salt("general-session-view")
            .selected_text(if view == View::Graphic {
                "Graphique"
            } else {
                "Terminal"
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut view, View::Terminal, "Terminal");
                ui.selectable_value(&mut view, View::Graphic, "Graphique");
            });
    });
    if view != before {
        cx.prefs().set(PREF_VIEW, view.pref());
    }
    let mut r = readability(cx.prefs());
    let (mut font, mut spacing) = (r.font_size, r.line_spacing);
    ui.horizontal(|ui| {
        ui.label("Taille de police");
        ui.add(egui::Slider::new(&mut font, 12.0..=28.0).step_by(1.0));
    });
    ui.horizontal(|ui| {
        ui.label("Interligne");
        ui.add(egui::Slider::new(&mut spacing, 1.0..=2.2).step_by(0.1));
    });
    ui.checkbox(&mut r.soft_theme, "Thème doux (contraste adouci)");
    cx.prefs().set(PREF_FONT, &font.to_string());
    cx.prefs().set(PREF_SPACING, &format!("{spacing:.1}"));
    cx.prefs().set(PREF_SOFT, &r.soft_theme.to_string());
}

/// The three « dossiers » fields of « Projets », drawn from the shared draft.
pub fn paths_fields(g: &mut GeneralUi, ui: &mut Ui, m: &Meta) {
    let d = &mut g.draft;
    text_field(
        ui,
        m,
        crate::settings_form::K_VAULT,
        "Coffre (vault)",
        "Dossier où le daemon écrit les notes et artefacts des runs.",
        &mut d.vault,
    );
    text_field(
        ui,
        m,
        crate::settings_form::K_CLONE_ROOT,
        "Dossier des clones",
        "Où les dépôts GitHub sont clonés pour une session.",
        &mut d.clone_root,
    );
    list_field(
        ui,
        m,
        crate::settings_form::K_ROOTS,
        "Racines autorisées",
        "Dossiers dans lesquels le daemon accepte de travailler. Vide : chemins des projets et coffre.",
        &mut d.allowed_roots,
        "D:/chemin/…",
    );
}
