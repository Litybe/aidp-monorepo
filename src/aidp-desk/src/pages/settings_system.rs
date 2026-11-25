//! Carte « Réglages système »: the daemon's `config.yaml` tuning keys, drawn generically from the JSON it returns.
use super::settings::{saved_text, section, status_ui, waiting};
use crate::actions::ActionState;
use crate::api::{client::ApiError, keys};
use crate::cx::Cx;
use crate::ui::{self, Tone};
use egui::{RichText, Ui};
use serde_json::{Map, Value};
use std::collections::BTreeSet;

const SYSTEM_ID: &str = "settings:system";
const SYSTEM_NAME: &str = "system";
const SYSTEM_PATH: &str = "/settings/system";
const CARD_TITLE: &str = "Réglages système";
const SYSTEM_FIELD: &str = "system";
const DEFAULTS_FIELD: &str = "defaults";
const PATH_SEP: char = '.';
const FLOAT_SPEED: f64 = 0.01;
const FLOAT_DECIMALS: usize = 2;
const INDENT_ID: &str = "settings-system";

const SECTION_TITLES: &[(&str, &str)] = &[
    ("gateway", "Passerelle"),
    ("programs", "Programmes externes"),
    ("network", "Réseau"),
    ("agents", "Agents et modèles"),
    ("doctor_tuning", "Doctor"),
    ("memory", "Mémoire"),
    ("caches", "Caches"),
];

const RESTART_SECTION: &str = "network";
/// Single fields outside [`RESTART_SECTION`] that also apply only at the next daemon start.
const RESTART_FIELDS: &[&str] = &["agents.embedding_model"];
const REINDEX_KEYS: &[&str] = &[
    "memory.markdown_max_chars",
    "memory.markdown_overlap_chars",
    "memory.code_max_chars",
];

const RESTART_HINT: &str = "redémarrage requis";
const REINDEX_HINT: &str = "s'applique aux fichiers indexés ensuite";
const MODIFIED_HINT: &str = "modifié";
const DEFAULT_PREFIX: &str = "défaut : ";
const RESET_LABEL: &str = "Rétablir le défaut";
const SAVE_LABEL: &str = "Enregistrer";
const CANCEL_LABEL: &str = "Annuler";
const RELOAD_NOTICE: &str = "Redémarrez le daemon pour appliquer les réglages marqués « redémarrage requis ».";

/// French help text per `section.field`; a key missing here is shown without description.
const FIELD_DOCS: &[(&str, &str)] = &[
    (
        "gateway.max_live_sessions",
        "Sessions actives en même temps; les suivantes sont mises en file.",
    ),
    (
        "gateway.read_only_sessions",
        "Sessions en mode plan actives en même temps par espace de travail.",
    ),
    (
        "gateway.max_open_streams",
        "Flux SSE ouverts en même temps.",
    ),
    (
        "gateway.agent_job_timeout_minutes",
        "Minutes max d'un job d'agent natif.",
    ),
    (
        "gateway.action_timeout_seconds",
        "Secondes max d'une action de flow sans limite propre.",
    ),
    (
        "gateway.git_push_timeout_seconds",
        "Secondes max d'une action de flow git push.",
    ),
    (
        "gateway.unity_refresh_timeout_seconds",
        "Secondes max d'une action de flow de rafraîchissement Unity.",
    ),
    ("programs.git", "Exécutable git lancé par les outils."),
    ("programs.gh", "Exécutable gh lancé par les outils."),
    (
        "programs.powershell",
        "Exécutable PowerShell lancé par les outils.",
    ),
    (
        "network.connect_timeout_seconds",
        "Délai de connexion des appels HTTP sortants.",
    ),
    (
        "network.read_timeout_seconds",
        "Délai de lecture des appels HTTP sortants.",
    ),
    (
        "network.write_timeout_seconds",
        "Délai d'écriture des appels HTTP sortants.",
    ),
    (
        "network.long_read_timeout_seconds",
        "Délai des appels longs (téléchargements de modèles, réponses en flux).",
    ),
    (
        "agents.pr_fix_model",
        "Modèle des sessions de correction de PR.",
    ),
    (
        "agents.distill_model",
        "Modèle qui distille les transcriptions en souvenirs.",
    ),
    (
        "agents.distill_timeout_seconds",
        "Secondes max d'une distillation.",
    ),
    (
        "agents.hook_deadline_seconds",
        "Secondes avant qu'un hook mémoire abandonne.",
    ),
    (
        "agents.embedding_model",
        "Modèle d'embedding de la mémoire.",
    ),
    (
        "doctor_tuning.max_transient_retries",
        "Relances automatiques d'un échec transitoire par run (0 : jamais).",
    ),
    (
        "doctor_tuning.max_transient_retries_per_ticket",
        "Relances automatiques par ticket (0 : jamais).",
    ),
    (
        "doctor_tuning.retry_backoff_base_ms",
        "Base du délai entre deux relances, en ms.",
    ),
    (
        "doctor_tuning.investigation_retry_delay_ms",
        "Attente avant de relancer une investigation échouée, en ms.",
    ),
    (
        "doctor_tuning.max_investigation_failures",
        "Investigations échouées avant que le doctor abandonne un incident.",
    ),
    (
        "doctor_tuning.tick_seconds",
        "Secondes entre deux passes du doctor.",
    ),
    (
        "doctor_tuning.waiting_external_minutes",
        "Minutes d'attente d'un tiers avant qu'un flow soit bloqué.",
    ),
    (
        "doctor_tuning.min_confidence",
        "Confiance minimale d'un diagnostic pour agir (0 à 1).",
    ),
    (
        "doctor_tuning.unity_heartbeat_stale_seconds",
        "Âge après lequel le heartbeat de l'éditeur Unity est périmé.",
    ),
    (
        "memory.markdown_max_chars",
        "Caractères d'un morceau Markdown.",
    ),
    (
        "memory.markdown_overlap_chars",
        "Chevauchement de deux morceaux Markdown (inférieur à la taille).",
    ),
    ("memory.code_max_chars", "Caractères d'un morceau de code."),
    (
        "memory.max_file_bytes",
        "Les fichiers plus gros ne sont pas indexés.",
    ),
    (
        "memory.stale_after_days",
        "Jours après lesquels un souvenir est signalé périmé.",
    ),
    (
        "memory.mmr_lambda",
        "Pertinence contre diversité des résultats (0 à 1).",
    ),
    (
        "memory.dedup_similarity",
        "Similarité au-dessus de laquelle deux souvenirs sont des doublons (0 à 1).",
    ),
    (
        "memory.busy_timeout_ms",
        "Attente sur une base mémoire verrouillée, en ms.",
    ),
    (
        "memory.vector_cache_max_bytes",
        "Mémoire occupée par les matrices de vecteurs en cache.",
    ),
    (
        "memory.vector_cache_max_matrices",
        "Matrices de vecteurs gardées en cache.",
    ),
    (
        "memory.vector_cache_idle_minutes",
        "Minutes d'inactivité avant qu'une matrice soit libérée.",
    ),
    ("memory.hook_max_chars", "Caractères injectés par un hook."),
    ("memory.hook_k", "Résultats injectés par un hook."),
    (
        "memory.source_weights",
        "Multiplicateur de score par source.",
    ),
    (
        "caches.pr_status_ttl_ms",
        "Durée de vie du statut des PR, en ms.",
    ),
    (
        "caches.pr_rules_ttl_ms",
        "Durée de vie des règles de merge des PR, en ms.",
    ),
    (
        "caches.squad_ttl_ms",
        "Durée de vie de la liste des PR de l'équipe, en ms.",
    ),
    (
        "caches.worktrees_ttl_seconds",
        "Durée de vie de la liste des worktrees, en secondes.",
    ),
    (
        "caches.ticket_pr_ttl_seconds",
        "Durée de vie de la PR d'un ticket, en secondes.",
    ),
    (
        "caches.catalog_ttl_seconds",
        "Durée de vie des catalogues, en secondes.",
    ),
    (
        "caches.memory_ttl_seconds",
        "Durée de vie du cache de la mémoire, en secondes.",
    ),
    (
        "caches.swr_max_entries",
        "Entrées gardées par cache stale-while-revalidate.",
    ),
    (
        "caches.template_catalog_refresh_ms",
        "Rafraîchissement du catalogue de templates, en ms.",
    ),
    (
        "caches.merge_probe_interval_ms",
        "Intervalle de la sonde de mergeabilité, en ms.",
    ),
];

/// How a JSON value is edited.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WidgetKind {
    Text,
    Integer,
    Float,
    Group,
    Unsupported,
}

/// The widget for a value: string, integer, float, nested object; anything else is read-only.
pub fn widget_kind(v: &Value) -> WidgetKind {
    match v {
        Value::String(_) => WidgetKind::Text,
        Value::Number(n) if n.is_i64() || n.is_u64() => WidgetKind::Integer,
        Value::Number(_) => WidgetKind::Float,
        Value::Object(_) => WidgetKind::Group,
        _ => WidgetKind::Unsupported,
    }
}

fn join(prefix: &str, key: &str) -> String {
    if prefix.is_empty() {
        key.to_string()
    } else {
        format!("{prefix}{PATH_SEP}{key}")
    }
}

/// The value at the `.`-separated `path`.
pub fn value_at<'a>(v: &'a Value, path: &str) -> Option<&'a Value> {
    path.split(PATH_SEP).try_fold(v, |cur, key| cur.get(key))
}

fn set_at(v: &mut Value, path: &str, new: Value) {
    let mut cur = v;
    for key in path.split(PATH_SEP) {
        let Some(next) = cur.get_mut(key) else { return };
        cur = next;
    }
    *cur = new;
}

/// Only the leaves of `draft` that differ from `base`, nested like the settings; `None` when nothing differs.
pub fn diff_body(base: &Value, draft: &Value) -> Option<Value> {
    let Value::Object(fields) = draft else {
        return (base != draft).then(|| draft.clone());
    };
    let mut out = Map::new();
    for (key, value) in fields {
        let changed = match base.get(key) {
            Some(old) => diff_body(old, value),
            None => Some(value.clone()),
        };
        if let Some(c) = changed {
            out.insert(key.clone(), c);
        }
    }
    (!out.is_empty()).then_some(Value::Object(out))
}

/// `fresh` (the new value in force) with the leaves listed in `touched` taken from `draft`.
pub fn merge_refresh(draft: &Value, touched: &BTreeSet<String>, fresh: &Value) -> Value {
    merge_at("", draft, touched, fresh)
}

fn merge_at(prefix: &str, draft: &Value, touched: &BTreeSet<String>, fresh: &Value) -> Value {
    let Value::Object(fields) = fresh else {
        return fresh.clone();
    };
    let mut out = Map::new();
    for (key, new) in fields {
        let path = join(prefix, key);
        let kept = match draft.get(key) {
            Some(mine) if touched.contains(&path) => mine.clone(),
            Some(mine) => merge_at(&path, mine, touched, new),
            None => new.clone(),
        };
        out.insert(key.clone(), kept);
    }
    Value::Object(out)
}

fn is_restart(path: &str) -> bool {
    path.split(PATH_SEP).next() == Some(RESTART_SECTION) || RESTART_FIELDS.contains(&path)
}

fn doc_of(path: &str) -> Option<&'static str> {
    FIELD_DOCS.iter().find(|(k, _)| *k == path).map(|(_, t)| *t)
}

fn shown(v: &Value) -> String {
    v.as_str().map_or_else(|| v.to_string(), String::from)
}

fn round_float(v: f64) -> f64 {
    let scale = 10f64.powi(FLOAT_DECIMALS as i32);
    (v * scale).round() / scale
}

/// Draft state of the card.
#[derive(Default)]
pub struct SystemUi {
    base: Value,
    defaults: Value,
    draft: Value,
    seen: Value,
    touched: BTreeSet<String>,
    saved: String,
    reload: bool,
}

impl SystemUi {
    fn new(system: &Value, defaults: &Value) -> Self {
        SystemUi {
            base: system.clone(),
            defaults: defaults.clone(),
            draft: system.clone(),
            seen: system.clone(),
            ..Default::default()
        }
    }

    /// A refetched value in force: untouched fields follow it, edited ones are kept.
    fn refresh(&mut self, system: &Value, defaults: &Value) {
        self.defaults = defaults.clone();
        if *system == self.seen {
            return;
        }
        self.seen = system.clone();
        self.draft = merge_refresh(&self.draft, &self.touched, system);
        self.base = system.clone();
    }

    fn cancel(&mut self) {
        self.draft = self.base.clone();
        self.touched.clear();
    }

    fn apply_reply(&mut self, reply: &Value) {
        if let Some(system) = reply.get(SYSTEM_FIELD) {
            self.base = system.clone();
            self.draft = system.clone();
        }
        if let Some(defaults) = reply.get(DEFAULTS_FIELD) {
            self.defaults = defaults.clone();
        }
        self.touched.clear();
        self.saved = saved_text(reply);
        if reply.get("reloadRequired").and_then(Value::as_bool) == Some(true) {
            self.reload = true;
        }
    }

    fn body(&self) -> Option<Value> {
        diff_body(&self.base, &self.draft).map(|d| serde_json::json!({ SYSTEM_FIELD: d }))
    }
}

/// One editable leaf; `Some` with the new value when the user changed it.
fn edit_value(ui: &mut Ui, path: &str, current: &Value) -> Option<Value> {
    match widget_kind(current) {
        WidgetKind::Text => {
            let mut s = current.as_str().unwrap_or_default().to_string();
            let changed = ui
                .add(egui::TextEdit::singleline(&mut s).desired_width(180.0))
                .changed();
            changed.then(|| Value::from(s))
        }
        WidgetKind::Integer => {
            let mut n = current.as_i64().unwrap_or(i64::MAX);
            let changed = ui
                .add(
                    egui::DragValue::new(&mut n)
                        .range(0..=i64::MAX)
                        .fixed_decimals(0),
                )
                .changed();
            changed.then(|| Value::from(n))
        }
        WidgetKind::Float => {
            let mut f = current.as_f64().unwrap_or_default();
            let changed = ui
                .add(
                    egui::DragValue::new(&mut f)
                        .speed(FLOAT_SPEED)
                        .range(0.0..=f64::MAX)
                        .fixed_decimals(FLOAT_DECIMALS),
                )
                .changed();
            changed.then(|| Value::from(round_float(f)))
        }
        WidgetKind::Group | WidgetKind::Unsupported => {
            ui::muted(ui, &format!("{path} : {}", shown(current)));
            None
        }
    }
}

fn fields_ui(ui: &mut Ui, ui_state: &mut SystemUi, prefix: &str) {
    let keys: Vec<String> = match value_at_prefix(&ui_state.draft, prefix) {
        Some(Value::Object(o)) => o.keys().cloned().collect(),
        _ => return,
    };
    for key in keys {
        let path = join(prefix, &key);
        let Some(current) = value_at(&ui_state.draft, &path).cloned() else {
            continue;
        };
        if widget_kind(&current) == WidgetKind::Group {
            ui.add_space(4.0);
            ui.label(RichText::new(&key).monospace());
            if let Some(doc) = doc_of(&path) {
                ui::muted(ui, doc);
            }
            ui.indent((INDENT_ID, &path), |ui| fields_ui(ui, ui_state, &path));
            continue;
        }
        field_ui(ui, ui_state, &path, &key, &current);
    }
}

fn value_at_prefix<'a>(v: &'a Value, prefix: &str) -> Option<&'a Value> {
    if prefix.is_empty() {
        Some(v)
    } else {
        value_at(v, prefix)
    }
}

fn field_ui(ui: &mut Ui, st: &mut SystemUi, path: &str, key: &str, current: &Value) {
    let modified = value_at(&st.base, path) != Some(current);
    let default = value_at(&st.defaults, path).cloned();
    let off_default = default.as_ref().is_some_and(|d| d != current);
    ui.horizontal_wrapped(|ui| {
        let mut name = RichText::new(key).monospace();
        if modified {
            name = name.color(Tone::Accent.color());
        }
        ui.label(name);
        if let Some(v) = edit_value(ui, path, current) {
            set_at(&mut st.draft, path, v);
            st.touched.insert(path.to_string());
        }
        if modified {
            ui.label(RichText::new(MODIFIED_HINT).color(Tone::Accent.color()));
        }
        if let (true, Some(d)) = (off_default, &default) {
            ui::muted(ui, &format!("{DEFAULT_PREFIX}{}", shown(d)));
            if ui::ghost_button(ui, RESET_LABEL).clicked() {
                set_at(&mut st.draft, path, d.clone());
                st.touched.insert(path.to_string());
            }
        }
    });
    ui.horizontal_wrapped(|ui| {
        if let Some(doc) = doc_of(path) {
            ui::muted(ui, doc);
        }
        if is_restart(path) {
            ui.label(RichText::new(RESTART_HINT).color(Tone::Warn.color()));
        }
        if REINDEX_KEYS.contains(&path) {
            ui.label(RichText::new(REINDEX_HINT).color(Tone::Warn.color()));
        }
    });
}

fn errors_ui(ui: &mut Ui, state: &ActionState) -> bool {
    let ActionState::Failed(ApiError::Http {
        message, errors, ..
    }) = state
    else {
        return false;
    };
    if errors.is_empty() {
        return false;
    }
    ui.vertical(|ui| {
        ui.colored_label(Tone::Danger.color(), message);
        for e in errors {
            ui.colored_label(Tone::Danger.color(), e);
        }
    });
    true
}

/// The « Réglages système » card: loads `GET /settings/system`, saves only the changed fields.
pub fn system_card(ui: &mut Ui, cx: &mut Cx, slot: &mut Option<SystemUi>) {
    let q = cx.get::<Value>(&keys::settings(SYSTEM_NAME), SYSTEM_PATH);
    let state = cx.action_state(SYSTEM_ID);
    section(ui, CARD_TITLE, |ui| {
        if waiting(ui, &q, CARD_TITLE) {
            return;
        }
        let Some(data) = &q.data else { return };
        let system = data.get(SYSTEM_FIELD).cloned().unwrap_or(Value::Null);
        let defaults = data.get(DEFAULTS_FIELD).cloned().unwrap_or(Value::Null);
        let st = slot.get_or_insert_with(|| SystemUi::new(&system, &defaults));
        st.refresh(&system, &defaults);
        if state == ActionState::Done {
            if let Some(reply) = cx.actions.take_result(SYSTEM_ID) {
                st.apply_reply(&reply);
                cx.invalidate(&keys::settings(SYSTEM_NAME));
            }
        }
        for (name, title) in SECTION_TITLES {
            if st.draft.get(name).is_none() {
                continue;
            }
            egui::CollapsingHeader::new(*title)
                .id_salt((INDENT_ID, name))
                .default_open(false)
                .show(ui, |ui| fields_ui(ui, st, name));
        }
        ui.add_space(4.0);
        if st.reload {
            ui.colored_label(Tone::Warn.color(), RELOAD_NOTICE);
        }
        let body = st.body();
        ui.horizontal(|ui| {
            let pending = state == ActionState::Pending;
            if ui
                .add_enabled(body.is_some() && !pending, egui::Button::new(SAVE_LABEL))
                .clicked()
            {
                st.saved.clear();
                cx.put(SYSTEM_ID, SYSTEM_PATH, body.clone(), None);
            }
            if ui
                .add_enabled(body.is_some() && !pending, egui::Button::new(CANCEL_LABEL))
                .clicked()
            {
                st.cancel();
            }
            if !errors_ui(ui, &state) {
                status_ui(ui, &state, &st.saved);
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn touched(paths: &[&str]) -> BTreeSet<String> {
        paths.iter().map(|p| p.to_string()).collect()
    }

    #[test]
    fn widget_kinds() {
        assert_eq!(widget_kind(&json!("git")), WidgetKind::Text);
        assert_eq!(widget_kind(&json!(300)), WidgetKind::Integer);
        assert_eq!(widget_kind(&json!(0.7)), WidgetKind::Float);
        assert_eq!(widget_kind(&json!(1.0)), WidgetKind::Float);
        assert_eq!(widget_kind(&json!({"a": 1})), WidgetKind::Group);
        assert_eq!(widget_kind(&json!(true)), WidgetKind::Unsupported);
        assert_eq!(widget_kind(&json!(null)), WidgetKind::Unsupported);
    }

    #[test]
    fn diff_is_nested_and_minimal() {
        let base = json!({"gateway": {"max_live_sessions": 32, "max_open_streams": 64},
            "memory": {"hook_k": 12, "source_weights": {"code": 1.0, "doc": 1.0}},
            "programs": {"git": "git"}});
        assert_eq!(diff_body(&base, &base), None);
        let mut draft = base.clone();
        set_at(&mut draft, "gateway.max_live_sessions", json!(8));
        set_at(&mut draft, "memory.source_weights.doc", json!(0.5));
        set_at(&mut draft, "programs.git", json!("/usr/bin/git"));
        assert_eq!(
            diff_body(&base, &draft),
            Some(json!({"gateway": {"max_live_sessions": 8},
                "memory": {"source_weights": {"doc": 0.5}},
                "programs": {"git": "/usr/bin/git"}}))
        );
    }

    #[test]
    fn diff_includes_new_keys() {
        let base = json!({"caches": {"a": 1}});
        let draft = json!({"caches": {"a": 1, "b": 2}});
        assert_eq!(diff_body(&base, &draft), Some(json!({"caches": {"b": 2}})));
    }

    #[test]
    fn refresh_keeps_touched_fields_only() {
        let draft = json!({"gateway": {"max_live_sessions": 8, "max_open_streams": 64},
            "memory": {"source_weights": {"code": 2.0, "doc": 1.0}}});
        let fresh = json!({"gateway": {"max_live_sessions": 32, "max_open_streams": 100},
            "memory": {"source_weights": {"code": 1.0, "doc": 1.1}, "hook_k": 5}});
        let t = touched(&["gateway.max_live_sessions", "memory.source_weights.code"]);
        assert_eq!(
            merge_refresh(&draft, &t, &fresh),
            json!({"gateway": {"max_live_sessions": 8, "max_open_streams": 100},
                "memory": {"source_weights": {"code": 2.0, "doc": 1.1}, "hook_k": 5}})
        );
        assert_eq!(merge_refresh(&draft, &touched(&[]), &fresh), fresh);
    }

    #[test]
    fn state_refresh_cancel_and_reply() {
        let sys = json!({"gateway": {"max_live_sessions": 32}});
        let mut st = SystemUi::new(&sys, &sys);
        set_at(&mut st.draft, "gateway.max_live_sessions", json!(4));
        st.touched.insert("gateway.max_live_sessions".into());
        st.refresh(&json!({"gateway": {"max_live_sessions": 50}}), &sys);
        assert_eq!(st.draft["gateway"]["max_live_sessions"], 4);
        assert_eq!(st.base["gateway"]["max_live_sessions"], 50);
        assert!(st.body().is_some());
        st.cancel();
        assert_eq!(st.draft["gateway"]["max_live_sessions"], 50);
        assert!(st.body().is_none());
        st.apply_reply(&json!({"system": {"gateway": {"max_live_sessions": 7}},
            "defaults": sys, "reloadRequired": true, "changed": true}));
        assert_eq!(st.draft["gateway"]["max_live_sessions"], 7);
        assert!(st.reload && st.touched.is_empty());
    }

    #[test]
    fn restart_and_docs() {
        assert!(is_restart("network.read_timeout_seconds"));
        assert!(is_restart("agents.embedding_model"));
        assert!(!is_restart("agents.pr_fix_model"));
        assert!(doc_of("memory.hook_k").is_some());
        assert!(doc_of("memory.nope").is_none());
    }
}
