//! Pure logic of the « Fournisseurs et routage des modèles » card: daemon mirrors, form drafts, the
//! `PUT /settings/providers` body (secrets → `keep`), chain parsing, dirty check, error paths. No egui here.
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

/// Ids the daemon refuses for a provider.
pub const RESERVED_IDS: [&str; 3] = ["auto", "fake", "default"];
pub const ROLES: [&str; 4] = ["analyzer", "planner", "executor", "reviewer"];
pub const KINDS: [&str; 3] = ["stage", "session", "delegation"];
pub const CLAUDE: &str = "claude";
pub const AUTO: &str = "auto";

// ---- GET /settings/providers (serde mirrors, every field defaulted) ----

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct EnvInfo {
    pub name: String,
    pub secret: bool,
    /// A value is stored (a secret's `value` itself is always null).
    pub set: bool,
    pub value: Option<String>,
}

/// A variable of the agent read from a variable of the daemon's environment: names only.
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct EnvFromInfo {
    pub name: String,
    pub source: String,
    /// The daemon's environment holds the source variable; absent away from the daemon PC.
    pub defined: Option<bool>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct ProviderInfo {
    pub id: String,
    pub builtin: bool,
    pub runner: Option<String>,
    pub program: Option<String>,
    pub args: Vec<String>,
    pub models: BTreeMap<String, String>,
    pub env: Vec<EnvInfo>,
    pub env_from: Vec<EnvFromInfo>,
    /// `refuse` or `allow`.
    pub unenforced_rules: String,
    pub on_subscription: bool,
    pub found: bool,
    /// The daemon offers it in the new-session picker.
    pub session_pickable: bool,
    pub version: Option<String>,
    /// RFC 3339.
    pub cooldown_until: Option<String>,
    pub unavailable_reason: Option<String>,
    /// Native voice dictation of the provider's CLI; `None` when it has none.
    pub voice: Option<VoiceInfo>,
}

/// A provider's voice dictation: the key to send the CLI, and whether a one-time setup is still needed.
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct VoiceInfo {
    pub key: String,
    pub setup_needed: bool,
}

/// A rule condition set; keys are snake_case on the wire and absent when unset.
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct WhenInfo {
    pub roles: Vec<String>,
    pub tiers: Vec<String>,
    pub kinds: Vec<String>,
    pub templates: Vec<String>,
    pub stages: Vec<String>,
    pub keywords: Vec<String>,
    pub min_prompt_chars: Option<u64>,
    pub max_prompt_chars: Option<u64>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct RuleInfo {
    pub name: String,
    pub when: WhenInfo,
    #[serde(rename = "use")]
    pub use_: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct RoutingInfo {
    pub default: Vec<String>,
    pub rules: Vec<RuleInfo>,
    pub max_utilization: Option<f64>,
    pub cooldown_minutes: Option<f64>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct ProvidersView {
    /// `None` = claude; may be `"auto"`.
    pub default: Option<String>,
    pub tiers: Vec<String>,
    pub runners: Vec<String>,
    pub providers: Vec<ProviderInfo>,
    pub routing: RoutingInfo,
    /// False: new secret values cannot be typed from this PC (only `keep` is sent).
    pub secrets_writable: bool,
}

impl ProvidersView {
    pub fn provider(&self, id: &str) -> Option<&ProviderInfo> {
        self.providers.iter().find(|p| p.id == id)
    }
}

// ---- route-preview ----

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Availability {
    pub provider: String,
    pub available: bool,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Preview {
    pub rule: Option<String>,
    pub chain: Vec<String>,
    pub availability: Vec<Availability>,
    pub chosen: Option<String>,
    pub none_available: bool,
}

/// What the « Aperçu » fields hold; empty = not sent.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PreviewDraft {
    pub role: String,
    pub model: String,
    pub kind: String,
    pub template: String,
    pub stage: String,
    pub prompt: String,
}

impl PreviewDraft {
    pub fn to_body(&self) -> Value {
        let mut m = Map::new();
        for (k, v) in [
            ("role", &self.role),
            ("model", &self.model),
            ("kind", &self.kind),
            ("template", &self.template),
            ("stage", &self.stage),
            ("prompt", &self.prompt),
        ] {
            if !v.trim().is_empty() {
                m.insert(
                    k.into(),
                    json!(if k == "prompt" { v.as_str() } else { v.trim() }),
                );
            }
        }
        Value::Object(m)
    }
}

// ---- text helpers ----

/// `a, b  c` → `["a","b","c"]` (commas and/or blanks; empties dropped).
pub fn split_list(text: &str) -> Vec<String> {
    text.split(|c: char| c == ',' || c.is_whitespace())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
        .collect()
}

/// Keywords may hold blanks: commas only.
pub fn split_commas(text: &str) -> Vec<String> {
    text.split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
        .collect()
}

/// Ids of a chain text that no provider carries (in order, once each).
pub fn unknown_ids(chain: &str, known: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for id in split_list(chain) {
        if !known.contains(&id) && !out.contains(&id) {
            out.push(id);
        }
    }
    out
}

/// `0.95` → `"95"`.
pub fn percent_text(v: Option<f64>) -> String {
    v.map_or(String::new(), |v| {
        ((v * 10_000.0).round() / 100.0).to_string()
    })
}

pub fn number_text(v: Option<f64>) -> String {
    v.map_or(String::new(), |v| v.to_string())
}

fn parse_f64(text: &str) -> Option<f64> {
    text.trim()
        .replace(',', ".")
        .parse::<f64>()
        .ok()
        .filter(|n| n.is_finite())
}

/// Names that look like a secret: password field for a new variable row.
pub fn looks_secret(name: &str) -> bool {
    let n = name.to_ascii_uppercase();
    ["TOKEN", "KEY", "SECRET", "PASS", "AUTH", "CRED", "COOKIE"]
        .iter()
        .any(|w| n.contains(w))
        || n.split('_').any(|w| w == "PAT")
}

/// A new provider id the daemon would take: no blank, not reserved, not already used.
pub fn valid_new_id(id: &str, existing: &[String]) -> Result<(), String> {
    let id = id.trim();
    if id.is_empty() {
        Err("identifiant vide".into())
    } else if id
        .chars()
        .any(|c| c.is_whitespace() || c == ',' || c == '.')
    {
        Err("espaces, virgules et points interdits".into())
    } else if RESERVED_IDS.contains(&id) {
        Err(format!("« {id} » est réservé"))
    } else if existing.iter().any(|e| e == id) {
        Err(format!("« {id} » existe déjà"))
    } else {
        Ok(())
    }
}

// ---- drafts ----

#[derive(Debug, Clone, Default, PartialEq)]
pub struct EnvDraft {
    pub name: String,
    pub secret: bool,
    /// Loaded from the daemon (name fixed; a secret keeps its stored value while `value` is empty).
    pub existing: bool,
    /// A secret value is stored on the daemon.
    pub set: bool,
    /// Typed value: the daemon's for a plain variable, only what the user typed for a secret.
    pub value: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct EnvFromDraft {
    pub name: String,
    pub source: String,
    pub defined: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ProviderDraft {
    pub id: String,
    pub builtin: bool,
    pub runner: String,
    pub program: String,
    pub args: String,
    pub models: BTreeMap<String, String>,
    pub env: Vec<EnvDraft>,
    pub env_from: Vec<EnvFromDraft>,
}

impl ProviderDraft {
    pub fn new(id: &str, runner: &str) -> Self {
        ProviderDraft {
            id: id.trim().into(),
            runner: runner.into(),
            ..Default::default()
        }
    }

    pub fn from_info(p: &ProviderInfo) -> Self {
        ProviderDraft {
            id: p.id.clone(),
            builtin: p.builtin,
            runner: p.runner.clone().unwrap_or_default(),
            program: p.program.clone().unwrap_or_default(),
            args: p.args.join(" "),
            models: p.models.clone(),
            env: p
                .env
                .iter()
                .map(|e| EnvDraft {
                    name: e.name.clone(),
                    secret: e.secret,
                    existing: true,
                    set: e.set,
                    value: if e.secret {
                        String::new()
                    } else {
                        e.value.clone().unwrap_or_default()
                    },
                })
                .collect(),
            env_from: p
                .env_from
                .iter()
                .map(|l| EnvFromDraft {
                    name: l.name.clone(),
                    source: l.source.clone(),
                    defined: l.defined.unwrap_or(false),
                })
                .collect(),
        }
    }

    /// The `claude` entry is omitted when it carries nothing.
    fn is_empty_claude(&self) -> bool {
        self.id == CLAUDE
            && self.program.trim().is_empty()
            && split_list(&self.args).is_empty()
            && self.models.values().all(|m| m.trim().is_empty())
            && self.env.is_empty()
            && self.env_from.is_empty()
    }

    fn to_json(&self, secrets_writable: bool) -> Value {
        let models: Map<String, Value> = self
            .models
            .iter()
            .filter(|(_, m)| !m.trim().is_empty())
            .map(|(t, m)| (t.clone(), json!(m.trim())))
            .collect();
        let mut env = Vec::new();
        for e in &self.env {
            let name = e.name.trim();
            if name.is_empty() {
                continue;
            }
            if !secrets_writable {
                if e.existing {
                    env.push(json!({ "name": name, "keep": true }));
                }
            } else if e.secret || (!e.existing && looks_secret(name)) {
                if e.value.is_empty() {
                    if e.existing && e.set {
                        env.push(json!({ "name": name, "keep": true }));
                    }
                } else if secrets_writable {
                    env.push(json!({ "name": name, "value": e.value }));
                } else if e.existing && e.set {
                    env.push(json!({ "name": name, "keep": true }));
                }
            } else {
                env.push(json!({ "name": name, "value": e.value }));
            }
        }
        let env_from: Vec<Value> = self
            .env_from
            .iter()
            .filter(|l| !l.name.trim().is_empty() && !l.source.trim().is_empty())
            .map(|l| json!({ "name": l.name.trim(), "source": l.source.trim() }))
            .collect();
        let runner = self.runner.trim();
        let program = self.program.trim();
        let mut body = json!({
            "id": self.id.trim(),
            "runner": if runner.is_empty() { Value::Null } else { json!(runner) },
            "program": if program.is_empty() { Value::Null } else { json!(program) },
            "models": models,
            "env": env,
            "envFrom": env_from,
        });
        if secrets_writable {
            body["args"] = json!(split_list(&self.args));
        }
        body
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct RuleDraft {
    pub name: String,
    pub roles: String,
    pub tiers: String,
    pub kinds: String,
    pub templates: String,
    pub stages: String,
    pub keywords: String,
    pub min_chars: String,
    pub max_chars: String,
    pub use_: String,
}

impl RuleDraft {
    pub fn from_info(r: &RuleInfo) -> Self {
        let w = &r.when;
        RuleDraft {
            name: r.name.clone(),
            roles: w.roles.join(", "),
            tiers: w.tiers.join(", "),
            kinds: w.kinds.join(", "),
            templates: w.templates.join(", "),
            stages: w.stages.join(", "),
            keywords: w.keywords.join(", "),
            min_chars: w.min_prompt_chars.map_or(String::new(), |n| n.to_string()),
            max_chars: w.max_prompt_chars.map_or(String::new(), |n| n.to_string()),
            use_: r.use_.join(", "),
        }
    }

    fn to_json(&self, i: usize, errors: &mut Vec<FormError>) -> Value {
        let mut when = Map::new();
        for (k, text, commas) in [
            ("roles", &self.roles, false),
            ("tiers", &self.tiers, false),
            ("kinds", &self.kinds, false),
            ("templates", &self.templates, false),
            ("stages", &self.stages, false),
            ("keywords", &self.keywords, true),
        ] {
            let l = if commas {
                split_commas(text)
            } else {
                split_list(text)
            };
            if !l.is_empty() {
                when.insert(k.into(), json!(l));
            }
        }
        for (k, text) in [
            ("min_prompt_chars", &self.min_chars),
            ("max_prompt_chars", &self.max_chars),
        ] {
            let t = text.trim();
            if t.is_empty() {
                continue;
            }
            match t.parse::<u64>() {
                Ok(n) => {
                    when.insert(k.into(), json!(n));
                }
                Err(_) => errors.push(FormError::new(
                    format!("routing.rules.{i}.when.{k}"),
                    "entier positif attendu",
                )),
            }
        }
        json!({ "name": self.name.trim(), "when": when, "use": split_list(&self.use_) })
    }
}

/// A problem found before sending (same `path` vocabulary as the daemon's).
#[derive(Debug, Clone, PartialEq)]
pub struct FormError {
    pub path: String,
    pub message: String,
}

impl FormError {
    fn new(path: String, message: &str) -> Self {
        FormError {
            path,
            message: message.into(),
        }
    }
}

/// The whole card as the form edits it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ProvidersForm {
    /// "" = null (claude).
    pub default: String,
    pub providers: Vec<ProviderDraft>,
    pub route_default: String,
    pub rules: Vec<RuleDraft>,
    /// Percent text (`95`).
    pub max_utilization: String,
    pub cooldown_minutes: String,
}

impl ProvidersForm {
    pub fn from_view(v: &ProvidersView) -> Self {
        ProvidersForm {
            default: v.default.clone().unwrap_or_default(),
            providers: v.providers.iter().map(ProviderDraft::from_info).collect(),
            route_default: v.routing.default.join(", "),
            rules: v.routing.rules.iter().map(RuleDraft::from_info).collect(),
            max_utilization: percent_text(v.routing.max_utilization),
            cooldown_minutes: number_text(v.routing.cooldown_minutes),
        }
    }

    pub fn ids(&self) -> Vec<String> {
        self.providers.iter().map(|p| p.id.clone()).collect()
    }

    /// Adds a provider at the end; false when the id is not acceptable.
    pub fn add_provider(&mut self, id: &str, runner: &str) -> bool {
        if valid_new_id(id, &self.ids()).is_err() {
            return false;
        }
        self.providers.push(ProviderDraft::new(id, runner));
        true
    }

    /// Removes a provider and, for a changed default, falls back to claude.
    pub fn remove_provider(&mut self, i: usize) {
        if i < self.providers.len() {
            let gone = self.providers.remove(i).id;
            if self.default == gone {
                self.default.clear();
            }
        }
    }

    /// Moves rule `i` by `delta` (-1 up, +1 down); false at the ends.
    pub fn move_rule(&mut self, i: usize, delta: isize) -> bool {
        let Some(j) = i
            .checked_add_signed(delta)
            .filter(|j| *j < self.rules.len())
        else {
            return false;
        };
        if i >= self.rules.len() {
            return false;
        }
        self.rules.swap(i, j);
        true
    }

    /// Unknown ids in the default chain and in each rule chain, as `(path, ids)`.
    pub fn unknown_chain_ids(&self) -> Vec<(String, Vec<String>)> {
        let known = self.ids();
        let mut out = Vec::new();
        let u = unknown_ids(&self.route_default, &known);
        if !u.is_empty() {
            out.push(("routing.default".to_string(), u));
        }
        for (i, r) in self.rules.iter().enumerate() {
            let u = unknown_ids(&r.use_, &known);
            if !u.is_empty() {
                out.push((format!("routing.rules.{i}.use"), u));
            }
        }
        out
    }

    /// The `PUT` body, or what stops the form being sent (unreadable numbers).
    pub fn to_body(&self, secrets_writable: bool) -> Result<Value, Vec<FormError>> {
        let mut errors = Vec::new();
        let rules: Vec<Value> = self
            .rules
            .iter()
            .enumerate()
            .map(|(i, r)| r.to_json(i, &mut errors))
            .collect();
        let mut routing = Map::new();
        routing.insert("default".into(), json!(split_list(&self.route_default)));
        routing.insert("rules".into(), json!(rules));
        let u = self.max_utilization.trim();
        if !u.is_empty() {
            match parse_f64(u) {
                Some(p) => {
                    routing.insert(
                        "maxUtilization".into(),
                        json!((p * 100.0).round() / 10_000.0),
                    );
                }
                None => errors.push(FormError::new(
                    "routing.maxUtilization".into(),
                    "pourcentage attendu",
                )),
            }
        }
        let c = self.cooldown_minutes.trim();
        if !c.is_empty() {
            match parse_f64(c) {
                Some(n) if n.fract() == 0.0 && n >= 0.0 => {
                    routing.insert("cooldownMinutes".into(), json!(n as u64));
                }
                Some(n) => {
                    routing.insert("cooldownMinutes".into(), json!(n));
                }
                None => errors.push(FormError::new(
                    "routing.cooldownMinutes".into(),
                    "nombre de minutes attendu",
                )),
            }
        }
        if !errors.is_empty() {
            return Err(errors);
        }
        let providers: Vec<Value> = self
            .providers
            .iter()
            .filter(|p| !p.is_empty_claude())
            .map(|p| p.to_json(secrets_writable))
            .collect();
        Ok(json!({
            "default": if self.default.is_empty() { Value::Null } else { json!(self.default) },
            "providers": providers,
            "routing": routing,
        }))
    }
}

// ---- server error paths ----

/// `providers.free.env.X: message` (how the client flattens `{path,message}`) → `(path, message)`.
/// A text without a path-looking prefix has no path.
pub fn split_error(e: &str) -> (Option<&str>, &str) {
    match e.split_once(": ") {
        Some((p, m))
            if !p.is_empty()
                && p.chars()
                    .all(|c| c.is_alphanumeric() || matches!(c, '.' | '_' | '-')) =>
        {
            (Some(p), m)
        }
        _ => (None, e),
    }
}

/// Messages whose path is exactly `path`.
pub fn errors_at(errors: &[String], path: &str) -> Vec<String> {
    errors
        .iter()
        .filter_map(|e| match split_error(e) {
            (Some(p), m) if p == path => Some(m.to_string()),
            _ => None,
        })
        .collect()
}

/// `(path, message)` of the errors at `prefix` or under it (`prefix.…`).
pub fn errors_under(errors: &[String], prefix: &str) -> Vec<(String, String)> {
    errors
        .iter()
        .filter_map(|e| match split_error(e) {
            (Some(p), m)
                if p == prefix || p.strip_prefix(prefix).is_some_and(|r| r.starts_with('.')) =>
            {
                Some((p.to_string(), m.to_string()))
            }
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const GET: &str = r#"{"default":"claude","tiers":["fabulous","high","medium","low"],"runners":["claude","gemini","antigravity"],
 "providers":[
  {"id":"claude","builtin":true,"runner":"claude","program":null,"args":[],"models":{},"env":[],"onSubscription":true,"found":true,"version":"2.1.332 (Claude Code)","cooldownUntil":null,"unavailableReason":null},
  {"id":"free","builtin":false,"runner":"claude","program":null,"args":[],"models":{"medium":"auto:coding"},
   "env":[{"name":"ANTHROPIC_AUTH_TOKEN","secret":true,"set":true,"value":null},{"name":"ANTHROPIC_BASE_URL","secret":false,"set":true,"value":"http://127.0.0.1:4000"}],
   "envFrom":[{"name":"OPENAI_API_KEY","source":"FREE_LLM_KEY","defined":true}],"unenforcedRules":"refuse",
   "onSubscription":false,"found":false,"version":null,"cooldownUntil":"2026-11-27T10:30:00.000Z","unavailableReason":"cooldown until 4102444800000"}],
 "routing":{"default":["free","claude"],"rules":[{"name":"decisions","when":{"roles":["planner"]},"use":["claude","free"]}],"maxUtilization":0.95,"cooldownMinutes":30},
 "secretsWritable":true}"#;

    fn view() -> ProvidersView {
        serde_json::from_str(GET).unwrap()
    }

    #[test]
    fn deserialises_the_documented_body() {
        let v = view();
        assert_eq!(v.default.as_deref(), Some("claude"));
        assert_eq!(v.tiers.len(), 4);
        assert_eq!(v.providers.len(), 2);
        let free = v.provider("free").unwrap();
        assert!(free.env[0].secret && free.env[0].set && free.env[0].value.is_none());
        assert_eq!(
            free.cooldown_until.as_deref(),
            Some("2026-11-27T10:30:00.000Z")
        );
        assert_eq!(v.routing.rules[0].when.roles, ["planner"]);
        assert_eq!(v.routing.rules[0].use_, ["claude", "free"]);
        assert_eq!(v.routing.max_utilization, Some(0.95));
        assert!(v.secrets_writable);
    }

    #[test]
    fn deserialises_an_older_partial_body() {
        let v: ProvidersView = serde_json::from_str(
            r#"{"default":null,"providers":[{"id":"x","runner":null,"extra":1}],"routing":{"rules":[{"when":{"min_prompt_chars":10}}]}}"#,
        )
        .unwrap();
        assert_eq!(v.default, None);
        assert!(!v.secrets_writable, "unknown = read-only secrets");
        assert_eq!(v.providers[0].runner, None);
        assert_eq!(v.routing.rules[0].when.min_prompt_chars, Some(10));
        assert_eq!(
            ProvidersView::default(),
            serde_json::from_str("{}").unwrap()
        );
    }

    #[test]
    fn unchanged_form_resends_secrets_as_keep() {
        let f = ProvidersForm::from_view(&view());
        let body = f.to_body(true).unwrap();
        // `claude` carries nothing: omitted.
        let ps = body["providers"].as_array().unwrap();
        assert_eq!(ps.len(), 1);
        assert_eq!(ps[0]["id"], "free");
        assert_eq!(
            ps[0]["env"],
            json!([
                {"name":"ANTHROPIC_AUTH_TOKEN","keep":true},
                {"name":"ANTHROPIC_BASE_URL","value":"http://127.0.0.1:4000"}
            ])
        );
        assert_eq!(
            ps[0]["envFrom"],
            json!([{"name":"OPENAI_API_KEY","source":"FREE_LLM_KEY"}])
        );
        assert_eq!(ps[0]["models"], json!({"medium":"auto:coding"}));
        assert_eq!(ps[0]["program"], Value::Null);
        assert_eq!(body["default"], "claude");
        assert_eq!(body["routing"]["maxUtilization"], json!(0.95));
        assert_eq!(body["routing"]["cooldownMinutes"], json!(30));
        assert_eq!(
            body["routing"]["rules"][0]["when"],
            json!({"roles":["planner"]})
        );
    }

    #[test]
    fn retyped_secret_sends_value_only_when_writable() {
        let mut f = ProvidersForm::from_view(&view());
        f.providers[1].env[0].value = "sk-new".into();
        let env = |b: &Value| b["providers"][0]["env"][0].clone();
        assert_eq!(
            env(&f.to_body(true).unwrap()),
            json!({"name":"ANTHROPIC_AUTH_TOKEN","value":"sk-new"})
        );
        assert_eq!(
            env(&f.to_body(false).unwrap()),
            json!({"name":"ANTHROPIC_AUTH_TOKEN","keep":true})
        );
    }

    #[test]
    fn removed_env_var_is_absent_and_new_rows_are_sent() {
        let mut f = ProvidersForm::from_view(&view());
        f.providers[1].env.remove(0);
        f.providers[1].env.push(EnvDraft {
            name: "FOO".into(),
            value: "1".into(),
            ..Default::default()
        });
        f.providers[1].env.push(EnvDraft {
            name: "MY_API_KEY".into(),
            value: "k".into(),
            ..Default::default()
        });
        f.providers[1].env.push(EnvDraft::default()); // blank name: dropped
        let b = f.to_body(true).unwrap();
        let env = b["providers"][0]["env"].as_array().unwrap();
        assert_eq!(env.len(), 3);
        assert!(!b.to_string().contains("ANTHROPIC_AUTH_TOKEN"));
        assert_eq!(env[1], json!({"name":"FOO","value":"1"}));
        assert_eq!(env[2], json!({"name":"MY_API_KEY","value":"k"}));
        let b = f.to_body(false).unwrap();
        assert_eq!(
            b["providers"][0]["env"],
            json!([{"name":"ANTHROPIC_BASE_URL","keep":true}])
        );
    }

    #[test]
    fn away_from_the_daemon_pc_args_are_left_out_and_every_variable_is_kept() {
        let f = ProvidersForm::from_view(&view());
        let body = f.to_body(false).unwrap();
        assert!(body["providers"][0].get("args").is_none());
        assert_eq!(
            body["providers"][0]["env"],
            json!([
                {"name":"ANTHROPIC_AUTH_TOKEN","keep":true},
                {"name":"ANTHROPIC_BASE_URL","keep":true}
            ])
        );
        assert_eq!(f.to_body(true).unwrap()["providers"][0]["args"], json!([]));
    }

    #[test]
    fn env_from_rows_are_sent_as_names_and_half_filled_rows_dropped() {
        let mut f = ProvidersForm::from_view(&view());
        f.providers[1].env_from.push(EnvFromDraft {
            name: " B ".into(),
            source: " C ".into(),
            defined: false,
        });
        f.providers[1].env_from.push(EnvFromDraft {
            name: "D".into(),
            ..Default::default()
        });
        let b = f.to_body(false).unwrap();
        assert_eq!(
            b["providers"][0]["envFrom"],
            json!([
                {"name":"OPENAI_API_KEY","source":"FREE_LLM_KEY"},
                {"name":"B","source":"C"}
            ])
        );
        assert_ne!(f, ProvidersForm::from_view(&view()));
    }

    #[test]
    fn claude_entry_sent_when_customised() {
        let mut f = ProvidersForm::from_view(&view());
        f.providers[0]
            .models
            .insert("high".into(), " opus-x ".into());
        let b = f.to_body(true).unwrap();
        assert_eq!(b["providers"][0]["id"], "claude");
        assert_eq!(b["providers"][0]["models"], json!({"high":"opus-x"}));
    }

    #[test]
    fn chains_are_parsed_and_trimmed() {
        assert_eq!(
            split_list(" claude ,free,, gemini  x "),
            ["claude", "free", "gemini", "x"]
        );
        assert_eq!(split_commas("a b, c ,,d"), ["a b", "c", "d"]);
        let mut f = ProvidersForm::from_view(&view());
        f.route_default = " free ,claude, ".into();
        f.rules[0].use_ = "claude,,ghost, ghost".into();
        f.rules[0].keywords = "fix bug, urgent".into();
        let b = f.to_body(true).unwrap();
        assert_eq!(b["routing"]["default"], json!(["free", "claude"]));
        assert_eq!(
            b["routing"]["rules"][0]["use"],
            json!(["claude", "ghost", "ghost"])
        );
        assert_eq!(
            b["routing"]["rules"][0]["when"]["keywords"],
            json!(["fix bug", "urgent"])
        );
        assert_eq!(
            f.unknown_chain_ids(),
            vec![("routing.rules.0.use".to_string(), vec!["ghost".to_string()])]
        );
    }

    #[test]
    fn rule_conditions_and_numbers() {
        let mut f = ProvidersForm::from_view(&view());
        f.rules[0].min_chars = " 100 ".into();
        f.rules[0].max_chars = "x".into();
        let e = f.to_body(true).unwrap_err();
        assert_eq!(e[0].path, "routing.rules.0.when.max_prompt_chars");
        f.rules[0].max_chars.clear();
        f.max_utilization = "90,5".into();
        f.cooldown_minutes = "12".into();
        let b = f.to_body(true).unwrap();
        assert_eq!(
            b["routing"]["rules"][0]["when"]["min_prompt_chars"],
            json!(100)
        );
        assert_eq!(b["routing"]["maxUtilization"], json!(0.905));
        assert_eq!(b["routing"]["cooldownMinutes"], json!(12));
        f.max_utilization = "abc".into();
        assert_eq!(
            f.to_body(true).unwrap_err()[0].path,
            "routing.maxUtilization"
        );
        f.max_utilization.clear();
        f.cooldown_minutes.clear();
        let b = f.to_body(true).unwrap();
        assert!(b["routing"].get("maxUtilization").is_none());
    }

    #[test]
    fn percent_round_trip() {
        assert_eq!(percent_text(Some(0.95)), "95");
        assert_eq!(percent_text(Some(0.905)), "90.5");
        assert_eq!(percent_text(None), "");
    }

    #[test]
    fn reorder_rules() {
        let mut f = ProvidersForm::default();
        for n in ["a", "b", "c"] {
            f.rules.push(RuleDraft {
                name: n.into(),
                ..Default::default()
            });
        }
        assert!(f.move_rule(2, -1));
        assert!(!f.move_rule(0, -1));
        assert!(!f.move_rule(2, 1));
        assert!(f.move_rule(0, 1));
        let names: Vec<&str> = f.rules.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, ["c", "a", "b"]);
    }

    #[test]
    fn dirty_check_by_comparison() {
        let base = ProvidersForm::from_view(&view());
        let mut f = base.clone();
        assert_eq!(f, base);
        f.providers[1].args = "--x".into();
        assert_ne!(f, base);
        let mut f = base.clone();
        f.providers[1].env[0].value = "typed".into();
        assert_ne!(f, base);
    }

    #[test]
    fn default_null_and_auto() {
        let mut f = ProvidersForm::from_view(&view());
        f.default.clear();
        assert_eq!(f.to_body(true).unwrap()["default"], Value::Null);
        f.default = "auto".into();
        assert_eq!(f.to_body(true).unwrap()["default"], "auto");
        let v: ProvidersView = serde_json::from_str(r#"{"default":"auto"}"#).unwrap();
        assert_eq!(ProvidersForm::from_view(&v).default, "auto");
        let v: ProvidersView = serde_json::from_str(r#"{"default":null}"#).unwrap();
        assert_eq!(ProvidersForm::from_view(&v).default, "");
    }

    #[test]
    fn add_and_remove_providers() {
        let mut f = ProvidersForm::from_view(&view());
        assert!(!f.add_provider("free", "claude"));
        assert!(!f.add_provider("auto", "claude"));
        assert!(!f.add_provider("  ", "claude"));
        assert!(f.add_provider(" gem ", "gemini"));
        let b = f.to_body(true).unwrap();
        assert_eq!(b["providers"][1]["id"], "gem");
        assert_eq!(b["providers"][1]["runner"], "gemini");
        f.default = "gem".into();
        f.remove_provider(2);
        assert_eq!(f.default, "");
        assert!(valid_new_id("a.b", &[]).is_err());
    }

    #[test]
    fn error_paths() {
        let errs: Vec<String> = [
            "providers.free.env.ANTHROPIC_AUTH_TOKEN: valeur interdite",
            "providers.free.runner: runner requis",
            "routing.rules.0.use: fournisseur inconnu",
            "routing.rules.10.name: vide",
            "rien de précis",
            "Not a path: x y",
        ]
        .map(String::from)
        .to_vec();
        assert_eq!(split_error(&errs[4]), (None, "rien de précis"));
        assert_eq!(split_error(&errs[5]).0, None);
        assert_eq!(errors_at(&errs, "providers.free.runner"), ["runner requis"]);
        assert_eq!(errors_under(&errs, "providers.free").len(), 2);
        assert_eq!(errors_under(&errs, "routing.rules.1").len(), 0);
        assert_eq!(errors_under(&errs, "routing.rules.0").len(), 1);
        assert_eq!(errors_under(&errs, "providers.fr").len(), 0);
    }

    #[test]
    fn preview_body_and_reply() {
        let d = PreviewDraft {
            role: "planner".into(),
            model: "high".into(),
            kind: "stage".into(),
            ..Default::default()
        };
        assert_eq!(
            d.to_body(),
            json!({"role":"planner","model":"high","kind":"stage"})
        );
        let p: Preview = serde_json::from_str(
            r#"{"rule":"decisions","chain":["claude","free"],"availability":[{"provider":"claude","available":true},{"provider":"free","available":false,"reason":"x"}],"chosen":"claude","noneAvailable":false}"#,
        )
        .unwrap();
        assert_eq!(p.chosen.as_deref(), Some("claude"));
        assert_eq!(p.availability[1].reason.as_deref(), Some("x"));
        let p: Preview =
            serde_json::from_str(r#"{"rule":null,"chain":[],"chosen":null,"noneAvailable":true}"#)
                .unwrap();
        assert!(p.none_available && p.rule.is_none());
    }
}
