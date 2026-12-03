//! Carte « Réglages système »: the daemon's `config.yaml` tuning keys, drawn generically from the JSON it returns.
use super::settings::{saved_text, section, status_ui, waiting};
use crate::actions::ActionState;
use crate::api::{client::ApiError, keys};
use crate::cx::Cx;
use crate::theme;
use crate::ui::{self, Tone};
use egui::{RichText, Ui};
use serde_json::{Map, Value};
use std::collections::BTreeSet;

const SYSTEM_ID: &str = "settings:system";
const SYSTEM_NAME: &str = "system";
const SYSTEM_PATH: &str = "/settings/system";
const CARD_TITLE: &str = "Réglages du daemon (config.yaml)";
const SYSTEM_FIELD: &str = "system";
const DEFAULTS_FIELD: &str = "defaults";
const PATH_SEP: char = '.';
const FLOAT_SPEED: f64 = 0.01;
const FLOAT_MIN_DECIMALS: usize = 2;
const FLOAT_MAX_DECIMALS: usize = 4;
const INT_SPEED_DIVISOR: u64 = 100;
const LIMITS_FIELD: &str = "limits";
const LIMIT_MIN: &str = "min";
const LIMIT_MAX: &str = "max";
const RANGE_SEP: &str = " – ";
const RANGE_PREFIX: &str = "plage : ";
const RESTART_KEY: &str = "agents.embedding_model";
const ISSUE_SEP: &str = ": ";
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

/// Sections the daemon refuses to change over HTTP: shown, never edited nor sent.
const READ_ONLY_SECTIONS: &[&str] = &["programs"];
/// Fallback for a daemon without `limits`: keys the server accepts only within 0..=1.
const RATIO_KEYS: &[&str] = &[
    "doctor_tuning.min_confidence",
    "memory.mmr_lambda",
    "memory.dedup_similarity",
];
const RATIO_MAX: f64 = 1.0;
const READ_ONLY_HINT: &str = "modifiable uniquement dans config.yaml";
const UNKNOWN_FIELD: &str = "unknown";
/// Reply field: the `system` values as written in `config.yaml`, before clamping.
const STORED_FIELD: &str = "stored";
const UNKNOWN_PREFIX: &str = "Clés inconnues dans config.yaml (ignorées) : ";
const UNKNOWN_SEP: &str = ", ";
const BELOW_MIN_PREFIX: &str = "inférieur au minimum (";
const BELOW_MIN_SUFFIX: &str = ")";

const RESTART_SECTION: &str = "network";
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
const RELOAD_NOTICE: &str =
    "Redémarrez le daemon pour appliquer les réglages réseau ou le modèle d'embedding.";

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
        return (!same_value(base, draft)).then(|| draft.clone());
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

/// Whether a change at `path` only applies after a daemon restart.
pub fn is_restart(path: &str) -> bool {
    path == RESTART_KEY || path.split(PATH_SEP).next() == Some(RESTART_SECTION)
}

fn doc_of(path: &str) -> Option<&'static str> {
    FIELD_DOCS.iter().find(|(k, _)| *k == path).map(|(_, t)| *t)
}

fn shown(v: &Value) -> String {
    v.as_str().map_or_else(|| v.to_string(), String::from)
}

/// Whether the section of `path` cannot be changed over HTTP.
pub fn is_read_only(path: &str) -> bool {
    path.split(PATH_SEP)
        .next()
        .is_some_and(|s| READ_ONLY_SECTIONS.contains(&s))
}

/// The `[min, max]` the server's `limits` object gives the number at `path`.
pub fn limit_at(limits: &Value, path: &str) -> Option<(f64, f64)> {
    let entry = value_at(limits, path)?;
    Some((
        entry.get(LIMIT_MIN)?.as_f64()?,
        entry.get(LIMIT_MAX)?.as_f64()?,
    ))
}

/// The range for the number at `path`: the server's limits; without a `limits` object the ratio table; a field absent from `limits` is `0..=f64::MAX`.
pub fn field_range(limits: &Value, path: &str) -> (f64, f64) {
    if limits.is_object() {
        limit_at(limits, path).unwrap_or((0.0, f64::MAX))
    } else if RATIO_KEYS.contains(&path) {
        (0.0, RATIO_MAX)
    } else {
        (0.0, f64::MAX)
    }
}

/// "min – max" for a field that has a limits entry.
pub fn range_text(limits: &Value, path: &str) -> Option<String> {
    let (lo, hi) = limit_at(limits, path)?;
    Some(format!("{RANGE_PREFIX}{lo}{RANGE_SEP}{hi}"))
}

/// The minimum of `path` when the in-force number is below it (an older file); `None` otherwise or without limits.
pub fn below_min(limits: &Value, path: &str, current: &Value) -> Option<f64> {
    let (lo, _) = limit_at(limits, path)?;
    current.as_f64().filter(|v| *v < lo).map(|_| lo)
}

/// The error text shown next to a field whose value is under its minimum `min`.
pub fn below_min_text(min: f64) -> String {
    format!("{BELOW_MIN_PREFIX}{min}{BELOW_MIN_SUFFIX}")
}

/// The unknown `config.yaml` keys the daemon reported; empty when absent (older daemon).
pub fn unknown_keys(data: &Value) -> Vec<String> {
    data.get(UNKNOWN_FIELD)
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(String::from)
                .collect()
        })
        .unwrap_or_default()
}

/// The warning line for the unknown keys; `None` when there are none.
pub fn unknown_line(keys: &[String]) -> Option<String> {
    (!keys.is_empty()).then(|| format!("{UNKNOWN_PREFIX}{}", keys.join(UNKNOWN_SEP)))
}

/// What happened that matters for the restart notice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReloadEvent {
    /// A PUT reply, with its `reloadRequired`.
    Saved { required: bool },
    /// A refetch succeeded after a failed one: the daemon came back.
    Reconnected,
}

/// The restart notice after `event`: raised by a reply that requires it, kept by a reply that does not, cleared on reconnection.
pub fn next_reload(reload: bool, event: ReloadEvent) -> bool {
    match event {
        ReloadEvent::Saved { required } => reload || required,
        ReloadEvent::Reconnected => false,
    }
}

/// Whether "Enregistrer" is enabled: something to send, no save pending, last fetch healthy.
pub fn save_enabled(has_changes: bool, pending: bool, fetch_failed: bool) -> bool {
    has_changes && !pending && !fetch_failed
}

/// Whether "Annuler" is enabled: purely local, so only the unsaved edits matter.
pub fn cancel_enabled(has_changes: bool) -> bool {
    has_changes
}

/// Every non-object leaf path of `system`: the fields that get rendered.
pub fn leaf_paths(system: &Value) -> BTreeSet<String> {
    fn walk(prefix: &str, v: &Value, out: &mut BTreeSet<String>) {
        match v {
            Value::Object(o) => o.iter().for_each(|(k, x)| walk(&join(prefix, k), x, out)),
            _ if !prefix.is_empty() => {
                out.insert(prefix.to_string());
            }
            _ => {}
        }
    }
    let mut out = BTreeSet::new();
    walk("", system, &mut out);
    out
}

/// Drops the entries of `map` whose path is not in `paths`.
pub fn prune_to<V>(map: &mut std::collections::BTreeMap<String, V>, paths: &BTreeSet<String>) {
    map.retain(|k, _| paths.contains(k));
}

/// Whether two leaves are the same value: strings trimmed, numbers compared as numbers.
pub fn same_value(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x.as_f64() == y.as_f64(),
        (Value::String(x), Value::String(y)) => x.trim() == y.trim(),
        _ => a == b,
    }
}

/// Records an edit of `path`: it stays in `touched` only while the draft differs from the value in force.
pub fn track_touch(touched: &mut BTreeSet<String>, base: &Value, path: &str, new: &Value) {
    if value_at(base, path).is_some_and(|old| same_value(old, new)) {
        touched.remove(path);
    } else {
        touched.insert(path.to_string());
    }
}

/// The kind of the field: the in-force value decides, except an integer-looking value whose default is a float.
pub fn field_kind(path: &str, current: &Value, defaults: &Value) -> WidgetKind {
    let kind = widget_kind(current);
    let default_is_float = value_at(defaults, path).map(widget_kind) == Some(WidgetKind::Float);
    if kind == WidgetKind::Integer && default_is_float {
        WidgetKind::Float
    } else {
        kind
    }
}

/// The new JSON float, or `None` when the number did not change; always a JSON float.
pub fn float_edit(prev: &Value, new: f64) -> Option<Value> {
    (new.is_finite() && prev.as_f64() != Some(new)).then(|| Value::from(new))
}

/// The new JSON integer, or `None` when the number did not change.
pub fn uint_edit(prev: &Value, new: u64) -> Option<Value> {
    (prev.as_u64() != Some(new)).then(|| Value::from(new))
}

/// Drag speed proportional to the magnitude of the value.
fn int_speed(n: u64) -> f64 {
    (n / INT_SPEED_DIVISOR).max(1) as f64
}

/// The speed of a drag: the one frozen when it started, else computed from the current value.
pub fn drag_speed(frozen: Option<f64>, value: u64) -> f64 {
    frozen.unwrap_or_else(|| int_speed(value))
}

fn u64_bound(v: f64) -> u64 {
    v.max(0.0) as u64
}

fn trim_strings(v: &Value) -> Value {
    match v {
        Value::String(s) => Value::from(s.trim()),
        Value::Object(o) => Value::Object(
            o.iter()
                .map(|(k, x)| (k.clone(), trim_strings(x)))
                .collect(),
        ),
        other => other.clone(),
    }
}

/// The PUT body: trimmed strings, read-only sections left out, only the changed leaves.
pub fn put_body(base: &Value, draft: &Value) -> Option<Value> {
    let mut d = trim_strings(draft);
    if let Value::Object(o) = &mut d {
        o.retain(|k, _| !READ_ONLY_SECTIONS.contains(&k.as_str()));
    }
    diff_body(base, &d).map(|d| serde_json::json!({ SYSTEM_FIELD: d }))
}

/// `path -> message` for the validation errors written `path: message`.
pub fn field_issues(errors: &[String]) -> std::collections::BTreeMap<String, String> {
    errors
        .iter()
        .filter_map(|e| e.split_once(ISSUE_SEP))
        .filter(|(p, _)| !p.is_empty() && !p.contains(' '))
        .map(|(p, m)| (p.to_string(), m.to_string()))
        .collect()
}

/// Draft state of the card.
#[derive(Default)]
pub struct SystemUi {
    base: Value,
    defaults: Value,
    limits: Value,
    stored: Value,
    draft: Value,
    seen: Value,
    touched: BTreeSet<String>,
    saved: String,
    reload: bool,
    fetch_failed: bool,
    unknown: Vec<String>,
    speeds: std::collections::BTreeMap<String, f64>,
    issues: std::collections::BTreeMap<String, String>,
}

impl SystemUi {
    fn new(system: &Value, defaults: &Value, limits: &Value) -> Self {
        SystemUi {
            limits: limits.clone(),
            base: system.clone(),
            defaults: defaults.clone(),
            draft: system.clone(),
            seen: system.clone(),
            ..Default::default()
        }
    }

    /// A refetched value in force: untouched fields follow it, edited ones are kept.
    fn refresh(&mut self, system: &Value, defaults: &Value, limits: &Value) {
        self.defaults = defaults.clone();
        self.limits = limits.clone();
        if *system == self.seen {
            return;
        }
        self.seen = system.clone();
        self.draft = merge_refresh(&self.draft, &self.touched, system);
        self.base = system.clone();
    }

    /// Records the fetch outcome; a success after a failure means the daemon came back.
    fn note_fetch(&mut self, failed: bool) {
        if !failed && self.fetch_failed {
            self.reload = next_reload(self.reload, ReloadEvent::Reconnected);
        }
        self.fetch_failed = failed;
    }

    /// Forgets per-field state of fields that no longer exist.
    fn prune(&mut self) {
        let paths = leaf_paths(&self.draft);
        prune_to(&mut self.speeds, &paths);
        prune_to(&mut self.issues, &paths);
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
        if let Some(limits) = reply.get(LIMITS_FIELD) {
            self.limits = limits.clone();
        }
        self.touched.clear();
        self.saved = saved_text(reply);
        if let Some(u) = reply.get(UNKNOWN_FIELD) {
            self.unknown = unknown_keys(&serde_json::json!({ UNKNOWN_FIELD: u }));
        }
        if let Some(stored) = reply.get(STORED_FIELD) {
            self.stored = stored.clone();
        }
        let required = reply.get("reloadRequired").and_then(Value::as_bool) == Some(true);
        self.reload = next_reload(self.reload, ReloadEvent::Saved { required });
    }

    fn body(&self) -> Option<Value> {
        put_body(&self.base, &self.draft)
    }

    /// Edits not saved yet.
    pub fn is_dirty(&self) -> bool {
        self.body().is_some()
    }
}

/// One editable leaf; `Some` with the new value when the user changed it.
fn edit_value(
    ui: &mut Ui,
    st: &mut SystemUi,
    path: &str,
    current: &Value,
    kind: WidgetKind,
) -> Option<Value> {
    match kind {
        WidgetKind::Text => {
            let mut s = current.as_str().unwrap_or_default().to_string();
            let changed = ui
                .add(egui::TextEdit::singleline(&mut s).desired_width(180.0))
                .changed();
            changed.then(|| Value::from(s))
        }
        WidgetKind::Integer => {
            let Some(mut n) = current.as_u64() else {
                ui::muted(ui, &shown(current));
                return None;
            };
            let start = n;
            let (lo, hi) = field_range(&st.limits, path);
            let speed = drag_speed(st.speeds.get(path).copied(), n);
            let resp = ui.add(
                egui::DragValue::new(&mut n)
                    .speed(speed)
                    .range(u64_bound(lo)..=u64_bound(hi))
                    .clamp_existing_to_range(false),
            );
            if resp.drag_started() {
                st.speeds.insert(path.to_string(), int_speed(start));
            } else if !resp.dragged() {
                st.speeds.remove(path);
            }
            resp.changed().then(|| uint_edit(current, n)).flatten()
        }
        WidgetKind::Float => {
            let mut f = current.as_f64().unwrap_or_default();
            let (lo, hi) = field_range(&st.limits, path);
            let changed = ui
                .add(
                    egui::DragValue::new(&mut f)
                        .speed(FLOAT_SPEED)
                        .range(lo..=hi)
                        .clamp_existing_to_range(false)
                        .min_decimals(FLOAT_MIN_DECIMALS)
                        .max_decimals(FLOAT_MAX_DECIMALS),
                )
                .changed();
            changed.then(|| float_edit(current, f)).flatten()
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
    let read_only = is_read_only(path);
    let kind = field_kind(path, current, &st.defaults);
    let modified =
        !read_only && !value_at(&st.base, path).is_some_and(|base| same_value(base, current));
    let default = value_at(&st.defaults, path).cloned();
    let off_default = !read_only && default.as_ref().is_some_and(|d| d != current);
    ui.horizontal_wrapped(|ui| {
        let mut name = RichText::new(key).monospace();
        if modified {
            name = name.color(Tone::Accent.color());
        }
        ui.label(name);
        if read_only {
            ui.label(RichText::new(shown(current)).monospace());
        } else if let Some(v) = edit_value(ui, st, path, current, kind) {
            track_touch(&mut st.touched, &st.base, path, &v);
            set_at(&mut st.draft, path, v);
        }
        if modified {
            ui.label(RichText::new(MODIFIED_HINT).color(Tone::Accent.color()));
        }
        if let Some(range) = range_text(&st.limits, path).filter(|_| !read_only) {
            ui::muted(ui, &range);
        }
        let stored = value_at(&st.stored, path).unwrap_or(&Value::Null);
        if let Some(min) = below_min(&st.limits, path, stored).filter(|_| !read_only) {
            ui.colored_label(Tone::Danger.color(), below_min_text(min));
        }
        if let (true, Some(d)) = (off_default, &default) {
            ui::muted(ui, &format!("{DEFAULT_PREFIX}{}", shown(d)));
            if ui::ghost_button(ui, RESET_LABEL).clicked() {
                track_touch(&mut st.touched, &st.base, path, d);
                set_at(&mut st.draft, path, d.clone());
            }
        }
    });
    ui.horizontal_wrapped(|ui| {
        if let Some(doc) = doc_of(path) {
            ui::muted(ui, doc);
        }
        if read_only {
            ui.label(RichText::new(READ_ONLY_HINT).color(Tone::Warn.color()));
        }
        if let Some(issue) = st.issues.get(path) {
            ui.colored_label(Tone::Danger.color(), issue);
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
        let fetch_error = q.error.as_ref().map(ToString::to_string);
        if let Some(e) = &fetch_error {
            ui.colored_label(Tone::Danger.color(), e);
        }
        let system = data.get(SYSTEM_FIELD).cloned().unwrap_or(Value::Null);
        let defaults = data.get(DEFAULTS_FIELD).cloned().unwrap_or(Value::Null);
        let limits = data.get(LIMITS_FIELD).cloned().unwrap_or(Value::Null);
        let st = slot.get_or_insert_with(|| SystemUi::new(&system, &defaults, &limits));
        st.refresh(&system, &defaults, &limits);
        st.unknown = unknown_keys(data);
        st.stored = data.get(STORED_FIELD).cloned().unwrap_or(Value::Null);
        st.note_fetch(fetch_error.is_some());
        st.issues = match &state {
            ActionState::Failed(ApiError::Http { errors, .. }) => field_issues(errors),
            _ => Default::default(),
        };
        if state == ActionState::Done {
            if let Some(reply) = cx.actions.take_result(SYSTEM_ID) {
                st.apply_reply(&reply);
                cx.invalidate(&keys::settings(SYSTEM_NAME));
            }
        }
        if fetch_error.is_none() {
            st.prune();
        }
        if let Some(line) = unknown_line(&st.unknown) {
            ui.colored_label(Tone::Warn.color(), line);
        }
        for (name, title) in SECTION_TITLES {
            if st.draft.get(name).is_none() {
                continue;
            }
            ui.add_space(theme::GAP);
            ui::section_title(ui, title);
            ui.add_space(4.0);
            fields_ui(ui, st, name);
        }
        ui.add_space(4.0);
        if st.reload {
            ui.colored_label(Tone::Warn.color(), RELOAD_NOTICE);
        }
        let body = st.body();
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            let pending = state == ActionState::Pending;
            let has_changes = body.is_some();
            if has_changes {
                ui.colored_label(Tone::Warn.color(), "modifications non enregistrées");
            }
            if ui
                .add_enabled(
                    save_enabled(has_changes, pending, fetch_error.is_some()),
                    egui::Button::new(SAVE_LABEL),
                )
                .clicked()
            {
                st.saved.clear();
                cx.put(SYSTEM_ID, SYSTEM_PATH, body.clone(), None);
            }
            if ui
                .add_enabled(cancel_enabled(has_changes), egui::Button::new(CANCEL_LABEL))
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
        let mut st = SystemUi::new(&sys, &sys, &Value::Null);
        set_at(&mut st.draft, "gateway.max_live_sessions", json!(4));
        st.touched.insert("gateway.max_live_sessions".into());
        st.refresh(
            &json!({"gateway": {"max_live_sessions": 50}}),
            &sys,
            &Value::Null,
        );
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

    #[test]
    fn put_body_never_has_read_only_sections() {
        let base = json!({"programs": {"git": "git"}, "gateway": {"hook": 1}});
        let mut draft = base.clone();
        set_at(&mut draft, "programs.git", json!("/usr/bin/git"));
        assert_eq!(put_body(&base, &draft), None);
        set_at(&mut draft, "gateway.hook", json!(2));
        assert_eq!(
            put_body(&base, &draft),
            Some(json!({"system": {"gateway": {"hook": 2}}}))
        );
        assert!(is_read_only("programs.git") && !is_read_only("gateway.hook"));
    }

    #[test]
    fn untouched_float_is_not_altered() {
        let base = json!({"memory": {"w": 0.125}});
        assert_eq!(float_edit(&json!(0.125), 0.125), None);
        assert_eq!(put_body(&base, &base), None);
        let mut draft = base.clone();
        set_at(
            &mut draft,
            "memory.w",
            float_edit(&json!(0.125), 0.2).unwrap(),
        );
        assert_eq!(
            put_body(&base, &draft),
            Some(json!({"system": {"memory": {"w": 0.2}}}))
        );
    }

    #[test]
    fn number_kinds_are_preserved() {
        let f = float_edit(&json!(0.5), 1.0).unwrap();
        assert!(f.is_f64() && f == json!(1.0));
        let i = uint_edit(&json!(5), 7).unwrap();
        assert!(i.is_u64() && i == json!(7));
        assert_eq!(uint_edit(&json!(268435456u64), 268435456), None);
        let defaults = json!({"memory": {"w": 1.0, "n": 3}});
        assert_eq!(
            field_kind("memory.w", &json!(1), &defaults),
            WidgetKind::Float
        );
        assert_eq!(
            field_kind("memory.n", &json!(3), &defaults),
            WidgetKind::Integer
        );
        assert_eq!(int_speed(5), 1.0);
        assert_eq!(int_speed(268435456), 2684354.0);
    }

    #[test]
    fn strings_are_trimmed_in_the_diff() {
        let base = json!({"agents": {"m": "a"}});
        assert_eq!(put_body(&base, &json!({"agents": {"m": " a "}})), None);
        assert_eq!(
            put_body(&base, &json!({"agents": {"m": "  b\t"}})),
            Some(json!({"system": {"agents": {"m": "b"}}}))
        );
    }

    #[test]
    fn limits_lookup_and_fallback() {
        let limits = json!({"gateway": {"max_live_sessions": {"min": 1, "max": 10000}},
            "memory": {"source_weights": {"ticket": {"min": 0.0, "max": 1000.0}}}});
        assert_eq!(
            limit_at(&limits, "gateway.max_live_sessions"),
            Some((1.0, 10000.0))
        );
        assert_eq!(
            field_range(&limits, "memory.source_weights.ticket"),
            (0.0, 1000.0)
        );
        assert_eq!(field_range(&limits, "caches.unknown"), (0.0, f64::MAX));
        assert_eq!(field_range(&Value::Null, "memory.mmr_lambda"), (0.0, 1.0));
        assert_eq!(
            field_range(&Value::Null, "memory.source_weights.code").1,
            f64::MAX
        );
        assert_eq!(
            range_text(&limits, "gateway.max_live_sessions").as_deref(),
            Some("plage : 1 – 10000")
        );
        assert_eq!(range_text(&Value::Null, "gateway.max_live_sessions"), None);
    }

    #[test]
    fn reload_notice_transitions() {
        let saved = |required| ReloadEvent::Saved { required };
        assert!(next_reload(false, saved(true)));
        assert!(next_reload(true, saved(false)));
        assert!(!next_reload(false, saved(false)));
        assert!(!next_reload(true, ReloadEvent::Reconnected));
        let mut st = SystemUi {
            reload: true,
            ..Default::default()
        };
        st.note_fetch(false);
        assert!(st.reload);
        st.note_fetch(true);
        assert!(st.reload);
        st.note_fetch(false);
        assert!(!st.reload);
    }

    #[test]
    fn button_predicates() {
        assert!(cancel_enabled(true) && !cancel_enabled(false));
        assert!(save_enabled(true, false, false));
        assert!(!save_enabled(true, false, true));
        assert!(!save_enabled(true, true, false));
        assert!(!save_enabled(false, false, false));
    }

    #[test]
    fn unknown_keys_line() {
        let data = json!({"unknown": ["gateway.max_live_sesions", "x.y"]});
        assert_eq!(
            unknown_line(&unknown_keys(&data)).as_deref(),
            Some("Clés inconnues dans config.yaml (ignorées) : gateway.max_live_sesions, x.y")
        );
        assert_eq!(unknown_line(&unknown_keys(&json!({"unknown": []}))), None);
        assert_eq!(unknown_line(&unknown_keys(&json!({}))), None);
    }

    #[test]
    fn prune_drops_vanished_fields() {
        let sys = json!({"gateway": {"a": 1}, "memory": {"w": {"x": 1.0}}});
        let paths = leaf_paths(&sys);
        assert_eq!(paths, touched(&["gateway.a", "memory.w.x"]));
        let mut speeds = std::collections::BTreeMap::from([
            ("gateway.a".to_string(), 1.0),
            ("gateway.gone".to_string(), 2.0),
        ]);
        prune_to(&mut speeds, &paths);
        assert_eq!(speeds.len(), 1);
        let mut st = SystemUi::new(&sys, &sys, &Value::Null);
        st.issues.insert("old.field".into(), "x".into());
        st.speeds.insert("old.field".into(), 1.0);
        st.prune();
        assert!(st.issues.is_empty() && st.speeds.is_empty());
    }

    #[test]
    fn below_min_detection_and_absent_limits() {
        let limits = json!({"memory": {"max_file_bytes": {"min": 65536, "max": 1000000}}});
        let p = "memory.max_file_bytes";
        assert_eq!(below_min(&limits, p, &json!(100)), Some(65536.0));
        assert_eq!(below_min(&limits, p, &json!(65536)), None);
        assert_eq!(below_min(&limits, "memory.other", &json!(1)), None);
        assert_eq!(below_min(&Value::Null, p, &json!(1)), None);
        assert_eq!(below_min_text(65536.0), "inférieur au minimum (65536)");
        assert_eq!(field_range(&Value::Null, p), (0.0, f64::MAX));
        let sys = json!({"memory": {"max_file_bytes": 100}});
        let mut draft = sys.clone();
        set_at(&mut draft, p, json!(70000));
        assert_eq!(
            put_body(&sys, &draft),
            Some(json!({"system": {"memory": {"max_file_bytes": 70000}}}))
        );
    }

    #[test]
    fn drag_speed_is_frozen() {
        let frozen = int_speed(1000);
        let speeds: Vec<f64> = [1000u64, 1010, 5000, 90000]
            .iter()
            .map(|v| drag_speed(Some(frozen), *v))
            .collect();
        assert!(speeds.iter().all(|s| *s == frozen));
        assert_eq!(drag_speed(None, 90000), 900.0);
    }

    #[test]
    fn edit_put_back_leaves_touched() {
        let base = json!({"gateway": {"max_live_sessions": 32}, "agents": {"m": "a"}});
        let mut draft = base.clone();
        let mut t = BTreeSet::new();
        track_touch(&mut t, &base, "gateway.max_live_sessions", &json!(8));
        set_at(&mut draft, "gateway.max_live_sessions", json!(8));
        assert!(t.contains("gateway.max_live_sessions"));
        track_touch(&mut t, &base, "gateway.max_live_sessions", &json!(32.0));
        set_at(&mut draft, "gateway.max_live_sessions", json!(32.0));
        track_touch(&mut t, &base, "agents.m", &json!(" a "));
        assert!(t.is_empty());
        assert_eq!(put_body(&base, &draft), None);
    }

    #[test]
    fn at_most_issue_maps_to_field() {
        let e = vec!["gateway.max_live_sessions: must be at most 10000".to_string()];
        assert_eq!(
            field_issues(&e)["gateway.max_live_sessions"],
            "must be at most 10000"
        );
    }

    #[test]
    fn issues_map_to_fields() {
        let e = vec![
            "memory.hook_k: trop grand".to_string(),
            "message libre".to_string(),
        ];
        let m = field_issues(&e);
        assert_eq!(m.len(), 1);
        assert_eq!(m["memory.hook_k"], "trop grand");
    }
}
