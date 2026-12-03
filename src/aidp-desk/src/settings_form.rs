//! Pure logic of the redesigned settings page: sections, unsaved-changes guard, chip lists,
//! `/settings/general` draft and its PUT body, project edit bodies. No egui here.
use serde_json::{json, Map, Value};

// ---- sections ----

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Section {
    #[default]
    General,
    Projects,
    Providers,
    Routing,
    Models,
    System,
    Advanced,
}

impl Section {
    pub const ALL: [Section; 7] = [
        Section::General,
        Section::Projects,
        Section::Providers,
        Section::Routing,
        Section::Models,
        Section::System,
        Section::Advanced,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Section::General => "general",
            Section::Projects => "projects",
            Section::Providers => "providers",
            Section::Routing => "routing",
            Section::Models => "models",
            Section::System => "system",
            Section::Advanced => "advanced",
        }
    }

    pub fn from_key(k: &str) -> Option<Section> {
        Section::ALL.into_iter().find(|s| s.key() == k)
    }

    pub fn label(self) -> &'static str {
        match self {
            Section::General => "Général",
            Section::Projects => "Projets",
            Section::Providers => "Fournisseurs",
            Section::Routing => "Routage",
            Section::Models => "Modèles",
            Section::System => "Système",
            Section::Advanced => "Avancé",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Section::General => "Connexion au daemon, notifications, démarrage et sessions.",
            Section::Projects => "Dossiers du daemon et dépôts que les flows peuvent modifier.",
            Section::Providers => {
                "Les LLM utilisables, le fournisseur par défaut et un test de routage."
            }
            Section::Routing => "Quel fournisseur répond à quoi, et quel flow traite quel ticket.",
            Section::Models => {
                "Quel niveau de modèle chaque étape utilise, selon le type de ticket."
            }
            Section::System => "Délais, caches et limites internes du daemon (config.yaml).",
            Section::Advanced => "Slots du dispatcher, catalogues et édition JSON du routage.",
        }
    }

    /// Sections edited through one shared draft and one save: moving between them loses nothing.
    pub fn shares_draft(self, other: Section) -> bool {
        use Section::*;
        matches!(
            (self, other),
            (General, Projects) | (Projects, General) | (Providers, Routing) | (Routing, Providers)
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Switch {
    Go,
    /// Unsaved changes would be dropped: ask first.
    Ask,
}

/// What to do when the user picks `to` while `from` is shown.
pub fn switch_guard(from: Section, to: Section, from_dirty: bool) -> Switch {
    if from == to || !from_dirty || from.shares_draft(to) {
        Switch::Go
    } else {
        Switch::Ask
    }
}

// ---- chip lists ----

/// Comma-separated text as distinct, trimmed values (order kept).
pub fn chips_of(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    chips_add(&mut out, text);
    out
}

pub fn chips_join(items: &[String]) -> String {
    items.join(", ")
}

/// Adds the comma-separated values of `raw` not already present; true when something was added.
pub fn chips_add(items: &mut Vec<String>, raw: &str) -> bool {
    let before = items.len();
    for v in raw.split(',').map(str::trim).filter(|v| !v.is_empty()) {
        if !items.iter().any(|i| i == v) {
            items.push(v.to_string());
        }
    }
    items.len() != before
}

pub fn chips_remove(items: &mut Vec<String>, i: usize) {
    if i < items.len() {
        items.remove(i);
    }
}

/// Moves `v[i]` by `delta` (Monter / Descendre); false at the ends.
pub fn move_item<T>(v: &mut [T], i: usize, delta: isize) -> bool {
    match i.checked_add_signed(delta) {
        Some(j) if j < v.len() && i < v.len() => {
            v.swap(i, j);
            true
        }
        _ => false,
    }
}

// ---- /settings/general ----

pub const PERMISSION_MODES: [(&str, &str); 4] = [
    ("default", "Demander avant d'agir"),
    ("acceptEdits", "Accepter les modifications de fichiers"),
    ("plan", "Plan : lecture seule"),
    ("bypassPermissions", "Tout autoriser (dangereux)"),
];

/// Keys of `env` / `restart` / issues for each field.
pub const K_VAULT: &str = "vault";
pub const K_CLONE_ROOT: &str = "clone_root";
pub const K_ROOTS: &str = "daemon.allowed_roots";
pub const K_ORIGINS: &str = "daemon.allowed_origins";
pub const K_CHAIN: &str = "daemon.max_chain_depth";
pub const K_UTIL: &str = "daemon.automation_max_utilization";
pub const K_AUTO_CLOSE: &str = "sessions.auto_close";
pub const K_PARALLEL: &str = "sessions.max_parallel";
pub const K_PERM: &str = "sessions.default_permission_mode";

/// What `config.json` holds for the general settings; `None` / empty = unset (daemon default).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GeneralDraft {
    pub vault: String,
    pub clone_root: String,
    pub allowed_roots: Vec<String>,
    pub allowed_origins: Vec<String>,
    pub max_chain_depth: Option<u32>,
    /// Percent (the daemon stores 0.1..=1.0).
    pub max_utilization_pct: Option<u32>,
    pub auto_close: Option<bool>,
    pub max_parallel: Option<u32>,
    pub permission_mode: Option<String>,
}

fn strs_at(v: &Value, path: &[&str]) -> Vec<String> {
    at(v, path)
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default()
}

fn at<'a>(v: &'a Value, path: &[&str]) -> Option<&'a Value> {
    path.iter().try_fold(v, |c, k| c.get(k))
}

fn str_at(v: &Value, path: &[&str]) -> String {
    at(v, path)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

fn u32_at(v: &Value, path: &[&str]) -> Option<u32> {
    at(v, path).and_then(Value::as_u64).map(|n| n as u32)
}

impl GeneralDraft {
    /// From a `values` / `effective` object of the daemon.
    pub fn from_values(v: &Value) -> Self {
        GeneralDraft {
            vault: str_at(v, &["vault"]),
            clone_root: str_at(v, &["clone_root"]),
            allowed_roots: strs_at(v, &["daemon", "allowed_roots"]),
            allowed_origins: strs_at(v, &["daemon", "allowed_origins"]),
            max_chain_depth: u32_at(v, &["daemon", "max_chain_depth"]),
            max_utilization_pct: at(v, &["daemon", "automation_max_utilization"])
                .and_then(Value::as_f64)
                .map(|f| (f * 100.0).round() as u32),
            auto_close: at(v, &["sessions", "auto_close"]).and_then(Value::as_bool),
            max_parallel: u32_at(v, &["sessions", "max_parallel"]),
            permission_mode: Some(str_at(v, &["sessions", "default_permission_mode"]))
                .filter(|s| !s.is_empty()),
        }
    }
}

fn text(s: &str) -> Value {
    let s = s.trim();
    if s.is_empty() {
        Value::Null
    } else {
        json!(s)
    }
}

fn list(l: &[String]) -> Value {
    if l.is_empty() {
        Value::Null
    } else {
        json!(l)
    }
}

fn opt<T: Into<Value>>(o: Option<T>) -> Value {
    o.map_or(Value::Null, Into::into)
}

/// Body of `PUT /settings/general`: only the fields that differ from `base`; a cleared field is `null`
/// (back to the default). `None` when nothing changed.
pub fn general_put_body(base: &GeneralDraft, draft: &GeneralDraft) -> Option<Value> {
    let mut root = Map::new();
    let mut daemon = Map::new();
    let mut sessions = Map::new();
    macro_rules! put {
        ($map:expr, $key:expr, $field:ident, $conv:expr) => {
            if base.$field != draft.$field {
                $map.insert($key.into(), $conv(&draft.$field));
            }
        };
    }
    put!(root, "vault", vault, |s: &String| text(s));
    put!(root, "clone_root", clone_root, |s: &String| text(s));
    put!(daemon, "allowed_roots", allowed_roots, |l: &Vec<String>| {
        list(l)
    });
    put!(daemon, "allowed_origins", allowed_origins, |l: &Vec<
        String,
    >| list(l));
    put!(daemon, "max_chain_depth", max_chain_depth, |o: &Option<
        u32,
    >| opt(*o));
    put!(
        daemon,
        "automation_max_utilization",
        max_utilization_pct,
        |o: &Option<u32>| opt(o.map(|p| f64::from(p) / 100.0))
    );
    put!(sessions, "auto_close", auto_close, |o: &Option<bool>| opt(
        *o
    ));
    put!(sessions, "max_parallel", max_parallel, |o: &Option<u32>| {
        opt(*o)
    });
    put!(
        sessions,
        "default_permission_mode",
        permission_mode,
        |o: &Option<String>| opt(o.clone())
    );
    if !daemon.is_empty() {
        root.insert("daemon".into(), Value::Object(daemon));
    }
    if !sessions.is_empty() {
        root.insert("sessions".into(), Value::Object(sessions));
    }
    (!root.is_empty()).then_some(Value::Object(root))
}

/// The variable overriding `key`, when the daemon reports one in `env`.
pub fn env_var<'a>(env: &'a Value, key: &str) -> Option<&'a str> {
    env.get(key).and_then(Value::as_str)
}

pub fn needs_restart(restart: &Value, key: &str) -> bool {
    restart
        .as_array()
        .is_some_and(|a| a.iter().any(|k| k.as_str() == Some(key)))
}

// ---- projects ----

/// Body of `PUT /projects/:id`: an empty test checkout clears it (`null`).
pub fn project_put_body(path: &str, test_checkout: &str) -> Value {
    json!({ "path": path.trim(), "testCheckout": text(test_checkout) })
}

/// Body of `POST /projects`; `None` for a blank path.
pub fn project_add_body(path: &str) -> Option<Value> {
    let p = path.trim();
    (!p.is_empty()).then(|| json!({ "path": p }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn section_keys_roundtrip() {
        for s in Section::ALL {
            assert_eq!(Section::from_key(s.key()), Some(s));
        }
        assert_eq!(Section::from_key("nope"), None);
    }

    #[test]
    fn guard_asks_only_when_dirty_and_leaving_the_draft() {
        use Section::*;
        assert_eq!(switch_guard(General, Models, false), Switch::Go);
        assert_eq!(switch_guard(General, Models, true), Switch::Ask);
        assert_eq!(switch_guard(Models, Models, true), Switch::Go);
        assert_eq!(switch_guard(Providers, Routing, true), Switch::Go);
        assert_eq!(switch_guard(Routing, Advanced, true), Switch::Ask);
        assert_eq!(switch_guard(Projects, General, true), Switch::Go);
    }

    #[test]
    fn chips_dedupe_add_remove() {
        let mut c = chips_of("a, b,a ,, c");
        assert_eq!(c, ["a", "b", "c"]);
        assert!(!chips_add(&mut c, "b"));
        assert!(chips_add(&mut c, "d, a, e"));
        assert_eq!(chips_join(&c), "a, b, c, d, e");
        chips_remove(&mut c, 1);
        chips_remove(&mut c, 99);
        assert_eq!(c, ["a", "c", "d", "e"]);
        let mut v = vec![1, 2, 3];
        assert!(move_item(&mut v, 2, -1));
        assert!(!move_item(&mut v, 0, -1));
        assert!(!move_item(&mut v, 2, 1));
        assert_eq!(v, [1, 3, 2]);
    }

    #[test]
    fn general_diff_and_null_reset() {
        let values = json!({"vault":"D:/V","daemon":{"max_chain_depth":4,"automation_max_utilization":0.8,
            "allowed_origins":["http://a"]},"sessions":{"auto_close":true,"default_permission_mode":"plan"}});
        let base = GeneralDraft::from_values(&values);
        assert_eq!(base.max_utilization_pct, Some(80));
        assert_eq!(general_put_body(&base, &base.clone()), None);

        let mut d = base.clone();
        d.max_chain_depth = None; // reset
        d.vault = "  ".into(); // cleared
        d.max_utilization_pct = Some(95);
        d.allowed_origins.push("https://b".into());
        d.auto_close = Some(false);
        d.max_parallel = Some(5);
        let body = general_put_body(&base, &d).unwrap();
        assert_eq!(
            body,
            json!({"vault":null,"daemon":{"max_chain_depth":null,"automation_max_utilization":0.95,
                "allowed_origins":["http://a","https://b"]},"sessions":{"auto_close":false,"max_parallel":5}})
        );
        let mut e = base.clone();
        e.allowed_origins.clear();
        assert_eq!(
            general_put_body(&base, &e).unwrap(),
            json!({"daemon":{"allowed_origins":null}})
        );
    }

    #[test]
    fn env_and_restart_lookup() {
        let env = json!({"vault":"AIDP_VAULT"});
        assert_eq!(env_var(&env, "vault"), Some("AIDP_VAULT"));
        assert_eq!(env_var(&env, "clone_root"), None);
        assert!(needs_restart(&json!(["vault"]), "vault"));
        assert!(!needs_restart(&json!(["vault"]), "daemon.max_chain_depth"));
    }

    #[test]
    fn project_bodies() {
        assert_eq!(
            project_put_body(" D:/p ", "  "),
            json!({"path":"D:/p","testCheckout":null})
        );
        assert_eq!(
            project_put_body("D:/p", "D:/t"),
            json!({"path":"D:/p","testCheckout":"D:/t"})
        );
        assert_eq!(project_add_body("  "), None);
        assert_eq!(project_add_body(" D:/x "), Some(json!({"path":"D:/x"})));
    }
}
