//! Pure logic of the settings and run forms (ports of RoutingForm / ModelsForm / run dialogs): no egui here.
use crate::api::types::Ticket;
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};

pub const TRACKS: [&str; 4] = ["quick", "standard", "deep", "bug"];
pub const ROUTES: [&str; 5] = ["code", "art", "map", "doc", "audio"];
pub const MODEL_IDS: [&str; 4] = ["low", "medium", "high", "fabulous"];

/// Display label of a model tier (with its Claude alias); other ids unchanged.
pub fn tier_label(id: &str) -> String {
    match claude_alias(id) {
        Some(a) => format!("{id} ({})", a[..1].to_uppercase() + &a[1..]),
        None => id.to_string(),
    }
}

/// Claude alias a tier falls back to on the builtin claude provider.
pub fn claude_alias(tier: &str) -> Option<&'static str> {
    match tier {
        "low" => Some("haiku"),
        "medium" => Some("sonnet"),
        "high" => Some("opus"),
        "fabulous" => Some("fable"),
        _ => None,
    }
}
pub const STAGE_IDS: [&str; 16] = [
    "prepare",
    "plan",
    "implement",
    "repro",
    "review",
    "verdict",
    "fix",
    "test",
    "report",
    "brief",
    "generate",
    "animate",
    "import",
    "graph",
    "rooms",
    "write",
];
/// Query keys of the catalogs (under no SSE prefix: refetched when stale).
pub const CAT_FLOWS: &str = "catalog/flows";
pub const CAT_TEMPLATES: &str = "catalog/templates";

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct CatalogFlow {
    pub id: String,
    pub name: Option<String>,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CatalogTemplate {
    pub id: String,
    pub name: Option<String>,
    pub stage_count: Option<u32>,
    /// Declared inputs: a list, or a map keyed by name (see `inputs_of`).
    pub inputs: Value,
}

pub const TEST_FLOWS_LABEL: &str = "Test Unity (checkout principal, une issue à la fois)";

pub fn to_list(text: &str) -> Vec<String> {
    text.split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
        .collect()
}

/// A rule as the form edits it: labels / keywords as comma-separated texts, other criteria kept as they came.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RuleDraft {
    pub labels: String,
    pub keywords: String,
    pub service: String,
    pub others: Map<String, Value>,
}

fn strings(v: Option<&Value>) -> Vec<String> {
    v.and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default()
}

impl RuleDraft {
    pub fn from_json(rule: &Value) -> Self {
        let mut others = rule
            .get("match")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        let mut labels: Vec<String> = others
            .remove("label")
            .and_then(|l| l.as_str().map(String::from))
            .into_iter()
            .collect();
        labels.extend(strings(others.remove("labels").as_ref()));
        RuleDraft {
            labels: labels.join(", "),
            keywords: strings(others.remove("keywords").as_ref()).join(", "),
            service: rule
                .get("service")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .into(),
            others,
        }
    }

    /// `labels` / `keywords` only when they hold something.
    pub fn to_json(&self) -> Value {
        let mut m = self.others.clone();
        for (k, text) in [("labels", &self.labels), ("keywords", &self.keywords)] {
            let l = to_list(text);
            if !l.is_empty() {
                m.insert(k.into(), json!(l));
            }
        }
        json!({ "match": m, "service": self.service.trim() })
    }

    /// Adds a known label once (the "+ label" select).
    pub fn add_label(&mut self, label: &str) {
        let mut l = to_list(&self.labels);
        if !l.iter().any(|x| x == label) {
            l.push(label.into());
            self.labels = l.join(", ");
        }
    }
}

/// `game-art` -> `art` when the flow id ends with a known route.
pub fn infer_route(flow_id: &str) -> Option<&'static str> {
    let (_, tail) = flow_id.rsplit_once('-')?;
    ROUTES.iter().copied().find(|r| *r == tail)
}

pub type Repo = Map<String, Value>;

/// `GET/PUT /settings/routing` as the form edits it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Routing {
    /// "" = none.
    pub track: String,
    pub rules: Vec<RuleDraft>,
    pub repos: BTreeMap<String, Repo>,
}

impl Routing {
    pub fn from_json(v: &Value) -> Self {
        Routing {
            track: v
                .pointer("/defaults/track")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .into(),
            rules: v
                .get("rules")
                .and_then(Value::as_array)
                .map(|a| a.iter().map(RuleDraft::from_json).collect())
                .unwrap_or_default(),
            repos: v
                .get("repos")
                .and_then(Value::as_object)
                .map(|o| {
                    o.iter()
                        .map(|(k, r)| (k.clone(), r.as_object().cloned().unwrap_or_default()))
                        .collect()
                })
                .unwrap_or_default(),
        }
    }

    pub fn to_json(&self) -> Value {
        let defaults = if self.track.is_empty() {
            json!({})
        } else {
            json!({ "track": self.track })
        };
        json!({
            "defaults": defaults,
            "rules": self.rules.iter().map(RuleDraft::to_json).collect::<Vec<_>>(),
            "repos": self.repos,
        })
    }

    /// Replaces the form by the JSON text (the "Appliquer au formulaire" button).
    pub fn apply_raw(&mut self, raw: &str) -> Result<(), String> {
        let v: Value = serde_json::from_str(raw).map_err(|e| format!("JSON invalide : {e}"))?;
        *self = Routing::from_json(&v);
        Ok(())
    }

    /// Flow ids no target uses yet.
    pub fn missing_flows(&self, flows: &[String]) -> Vec<String> {
        let used: BTreeSet<&str> = self
            .repos
            .values()
            .filter_map(|r| r.get("flow").and_then(Value::as_str))
            .collect();
        flows
            .iter()
            .filter(|f| !used.contains(f.as_str()))
            .cloned()
            .collect()
    }

    /// One target per flow (named after it) and, when the flow implies a route, the `aidp:<route>` rule.
    pub fn add_flows(&mut self, ids: &[String]) {
        for id in ids {
            if self.repos.contains_key(id) {
                continue;
            }
            let mut repo = Repo::new();
            repo.insert("flow".into(), json!(id));
            if let Some(route) = infer_route(id) {
                repo.insert("route".into(), json!(route));
                self.rules.push(RuleDraft {
                    labels: format!("aidp:{route}"),
                    service: id.clone(),
                    ..Default::default()
                });
            }
            self.repos.insert(id.clone(), repo);
        }
    }

    /// Empty value removes the field.
    pub fn set_field(&mut self, target: &str, field: &str, value: &str) {
        if let Some(r) = self.repos.get_mut(target) {
            if value.is_empty() {
                r.remove(field);
            } else {
                r.insert(field.into(), json!(value));
            }
        }
    }
}

pub type ModelPolicy = BTreeMap<String, BTreeMap<String, String>>;

/// Drops empty choices and routes left empty before the table goes to the daemon.
pub fn clean_models(models: &ModelPolicy) -> ModelPolicy {
    models
        .iter()
        .filter_map(|(route, stages)| {
            let kept: BTreeMap<_, _> = stages
                .iter()
                .filter(|(_, m)| !m.is_empty())
                .map(|(s, m)| (s.clone(), m.clone()))
                .collect();
            (!kept.is_empty()).then(|| (route.clone(), kept))
        })
        .collect()
}

/// The usual stage ids first, then the ones the policy names that the daemon does not list.
pub fn stage_rows(stages: &[String], models: &ModelPolicy) -> Vec<String> {
    let mut rows: Vec<String> = if stages.is_empty() {
        STAGE_IDS.iter().map(|s| s.to_string()).collect()
    } else {
        stages.to_vec()
    };
    let extra: BTreeSet<&String> = models.values().flat_map(|s| s.keys()).collect();
    let more: Vec<String> = extra
        .into_iter()
        .filter(|s| !rows.contains(s))
        .cloned()
        .collect();
    rows.extend(more);
    rows
}

// ---- run dialogs ----

/// One declared input of a template.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TInput {
    pub name: String,
    pub label: Option<String>,
    pub description: Option<String>,
    /// `string` (default), `text`, `number`, `boolean`, `enum`.
    pub kind: String,
    pub required: bool,
    pub default: Value,
    pub options: Vec<String>,
}

fn tinput(name: &str, d: &Value) -> TInput {
    let s = |k: &str| d.get(k).and_then(Value::as_str).map(String::from);
    TInput {
        name: name.into(),
        label: s("label"),
        description: s("description"),
        kind: s("type").unwrap_or_default(),
        required: d.get("required").and_then(Value::as_bool) == Some(true),
        default: d.get("default").cloned().unwrap_or(Value::Null),
        options: strings(d.get("options")),
    }
}

/// Declared inputs, whether the daemon sends a list or a map keyed by name.
pub fn inputs_of(inputs: &Value) -> Vec<TInput> {
    match inputs {
        Value::Array(a) => a
            .iter()
            .filter_map(|d| Some(tinput(d.get("name")?.as_str()?, d)))
            .collect(),
        Value::Object(o) => o.iter().map(|(k, d)| tinput(k, d)).collect(),
        _ => vec![],
    }
}

/// Values to send: empty fields leave, numbers become numbers.
pub fn build_inputs(inputs: &[TInput], values: &BTreeMap<String, Value>) -> Map<String, Value> {
    let mut out = Map::new();
    for i in inputs {
        let v = values.get(&i.name).unwrap_or(&i.default);
        let v = match v {
            Value::Null => continue,
            Value::String(s) if s.is_empty() => continue,
            Value::String(s) if i.kind == "number" => match s.trim().parse::<f64>() {
                Ok(n) => json!(n),
                Err(_) => continue,
            },
            v => v.clone(),
        };
        out.insert(i.name.clone(), v);
    }
    out
}

/// A required, non-boolean input has no value.
pub fn missing_required(inputs: &[TInput], body: &Map<String, Value>) -> bool {
    inputs
        .iter()
        .any(|i| i.required && i.kind != "boolean" && !body.contains_key(&i.name))
}

/// Body of `POST /runs/start`.
pub fn global_run_body(
    template: &str,
    project: &str,
    track: &str,
    inputs: Map<String, Value>,
) -> Value {
    let mut b = json!({ "template": template, "inputs": inputs, "track": track });
    if !project.is_empty() {
        b["project"] = json!(project);
    }
    b
}

/// Body of `POST /tickets/:key/start`: a flow or a template alone.
pub fn ticket_run_body(flow: Option<&str>, template: &str, track: &str, force: bool) -> Value {
    let mut b = match flow {
        Some(f) => json!({ "flow": f }),
        None => json!({ "template": template }),
    };
    b["track"] = json!(track);
    if force {
        b["force"] = json!(true);
    }
    b
}

/// Port of `routeOf`: the ticket's route, else from its labels, else code.
pub fn route_of(t: &Ticket) -> String {
    if let Some(r) = t.route.as_deref().filter(|r| !r.is_empty()) {
        return r.into();
    }
    for l in &t.labels {
        if ["pixelart", "art", "sprite"].contains(&l.as_str())
            || l.starts_with("pixel:")
            || l.starts_with("asset:")
        {
            return "art".into();
        }
        if ["map", "ldtk", "level", "salle"].contains(&l.as_str()) {
            return "map".into();
        }
        if ["doc", "bible", "documentation"].contains(&l.as_str()) {
            return "doc".into();
        }
        if ["audio", "sfx", "music"].contains(&l.as_str()) {
            return "audio".into();
        }
    }
    "code".into()
}

/// `#n`: the GitHub number, else the trailing digits of the key.
pub fn ticket_number(t: &Ticket) -> String {
    if let Some(n) = t.github_number.filter(|n| *n > 0) {
        return format!("#{n}");
    }
    let digits: String = t
        .key
        .chars()
        .rev()
        .take_while(char::is_ascii_digit)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    if digits.is_empty() {
        t.key.clone()
    } else {
        format!("#{digits}")
    }
}

/// Ticket sits in the `triage` or `blocked` column (port of the head of `columnOf`): launching needs « Forcer ».
pub fn not_ready(t: &Ticket) -> bool {
    let has = |l: &str| t.labels.iter().any(|x| x == l);
    let status = t.status.as_str();
    if status == "cancelled" || status == "done" || has("aidp:skip") || has("aidp:done") {
        return false;
    }
    let blocked = status == "blocked" || status.starts_with("blocked:") || has("aidp:blocked");
    if blocked || has("aidp:triage") {
        return true;
    }
    t.flow_summary
        .as_ref()
        .is_some_and(|f| ["failed", "escalated", "aborted"].contains(&f.status.as_str()))
}

/// Flow routed to this ticket: its service's entry first, else the first entry of its route.
pub fn routed_flow(service: Option<&str>, route: &str, routing: &Value) -> String {
    let Some(repos) = routing.get("repos").and_then(Value::as_object) else {
        return String::new();
    };
    fn flow(r: &Value) -> Option<&str> {
        r.get("flow")
            .and_then(Value::as_str)
            .filter(|f| !f.is_empty())
    }
    if let Some(f) = service.and_then(|s| repos.get(s)).and_then(flow) {
        return f.into();
    }
    repos
        .values()
        .find(|r| r.get("route").and_then(Value::as_str) == Some(route) && flow(r).is_some())
        .and_then(flow)
        .unwrap_or_default()
        .into()
}

/// Catalog flow ids split into the dev ones and the `game-test-*` ones.
pub fn split_flows(ids: &[String]) -> (Vec<String>, Vec<String>) {
    ids.iter()
        .cloned()
        .partition(|id| !id.starts_with("game-test-"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ticket(route: Option<&str>, status: &str) -> Ticket {
        Ticket {
            key: "GH-12".into(),
            status: status.into(),
            route: route.map(String::from),
            ..Default::default()
        }
    }

    #[test]
    fn rule_roundtrip_keeps_others() {
        let v = json!({"match":{"label":"a","labels":["b"],"keywords":["x","y"],"component":"ui"},"service":"game-art"});
        let d = RuleDraft::from_json(&v);
        assert_eq!((d.labels.as_str(), d.keywords.as_str()), ("a, b", "x, y"));
        assert_eq!(d.others["component"], "ui");
        let out = d.to_json();
        assert_eq!(out["match"]["labels"], json!(["a", "b"]));
        assert_eq!(out["match"]["component"], "ui");
        let empty = RuleDraft {
            service: " s ".into(),
            ..Default::default()
        };
        assert_eq!(empty.to_json(), json!({"match":{},"service":"s"}));
    }

    #[test]
    fn route_inference_and_add_flows() {
        assert_eq!(infer_route("game-art"), Some("art"));
        assert_eq!(infer_route("game-audio"), Some("audio"));
        assert_eq!(infer_route("game-test-code"), Some("code"));
        assert_eq!(infer_route("custom"), None);
        let mut r = Routing::default();
        r.add_flows(&["game-art".into(), "game-audio".into(), "custom".into()]);
        assert_eq!(r.repos["game-art"]["route"], "art");
        assert_eq!(r.repos["game-audio"]["route"], "audio");
        assert!(!r.repos["custom"].contains_key("route"));
        assert_eq!(r.rules.len(), 2);
        assert_eq!(r.rules[0].labels, "aidp:art");
        assert_eq!(r.rules[1].labels, "aidp:audio");
        r.add_flows(&["game-art".into()]);
        assert_eq!(r.rules.len(), 2, "no duplicate");
        assert_eq!(r.missing_flows(&["game-art".into(), "x".into()]), vec!["x"]);
    }

    #[test]
    fn routing_json_roundtrip() {
        let v = json!({"defaults":{"track":"deep"},"rules":[{"match":{"labels":["aidp:art"]},"service":"a"}],"repos":{"a":{"flow":"game-art"}}});
        let r = Routing::from_json(&v);
        assert_eq!(r.to_json(), v);
        let mut r2 = Routing::default();
        assert_eq!(r2.to_json()["defaults"], json!({}));
        assert!(r2
            .apply_raw("{nope")
            .unwrap_err()
            .starts_with("JSON invalide"));
        r2.apply_raw(&v.to_string()).unwrap();
        assert_eq!(r2, r);
        r2.set_field("a", "flow", "");
        assert!(r2.repos["a"].is_empty());
    }

    #[test]
    fn models_clean_and_rows() {
        let mut m = ModelPolicy::new();
        m.entry("code".into())
            .or_default()
            .insert("plan".into(), "high".into());
        m.entry("code".into())
            .or_default()
            .insert("fix".into(), String::new());
        m.entry("art".into())
            .or_default()
            .insert("odd".into(), String::new());
        assert_eq!(clean_models(&m).len(), 1);
        assert_eq!(clean_models(&m)["code"].len(), 1);
        let rows = stage_rows(&["plan".into()], &m);
        assert_eq!(rows, vec!["plan", "fix", "odd"]);
        assert_eq!(stage_rows(&[], &ModelPolicy::new()).len(), 16);
    }

    #[test]
    fn inputs_list_or_map() {
        let list = json!([{"name":"goal","required":true},{"name":"n","type":"number"}]);
        let map = json!({"goal":{"required":true},"n":{"type":"number"}});
        assert_eq!(inputs_of(&list).len(), 2);
        let ins = inputs_of(&map);
        assert_eq!(ins.len(), 2);
        let mut v = BTreeMap::new();
        assert!(missing_required(&ins, &build_inputs(&ins, &v)));
        v.insert("goal".into(), json!("sauter"));
        v.insert("n".into(), json!("3"));
        let body = build_inputs(&ins, &v);
        assert_eq!(body["n"], json!(3.0));
        assert!(!missing_required(&ins, &body));
        v.insert("goal".into(), json!(""));
        assert!(missing_required(&ins, &build_inputs(&ins, &v)));
    }

    #[test]
    fn bodies_match_react() {
        let ins = vec![TInput {
            name: "dry".into(),
            kind: "boolean".into(),
            ..Default::default()
        }];
        let mut v = BTreeMap::new();
        v.insert("dry".into(), json!(true));
        assert_eq!(
            global_run_body("dev", "p1", "standard", build_inputs(&ins, &v)),
            json!({"template":"dev","inputs":{"dry":true},"track":"standard","project":"p1"})
        );
        assert_eq!(
            global_run_body("dev", "", "bug", Map::new())["track"],
            "bug"
        );
        assert!(global_run_body("dev", "", "bug", Map::new())
            .get("project")
            .is_none());
        assert_eq!(
            ticket_run_body(Some("game-art"), "", "standard", false),
            json!({"flow":"game-art","track":"standard"})
        );
        assert_eq!(
            ticket_run_body(None, "dev", "bug", true),
            json!({"template":"dev","track":"bug","force":true})
        );
    }

    #[test]
    fn routing_of_ticket() {
        let routing = json!({"repos":{"code":{"flow":"game-code","route":"code"},"art":{"flow":"game-art","route":"art"}}});
        let t = ticket(Some("art"), "todo");
        assert_eq!(
            routed_flow(t.service.as_deref(), &route_of(&t), &routing),
            "game-art"
        );
        assert_eq!(routed_flow(Some("code"), "art", &routing), "game-code");
        assert_eq!(routed_flow(None, "doc", &routing), "");
        let mut l = ticket(None, "todo");
        l.labels = vec!["pixel:x".into()];
        assert_eq!(route_of(&l), "art");
        assert_eq!(route_of(&ticket(None, "todo")), "code");
    }

    #[test]
    fn readiness_and_numbers() {
        assert!(not_ready(&ticket(None, "blocked: attend GH-9")));
        assert!(!not_ready(&ticket(None, "todo")));
        assert!(!not_ready(&ticket(None, "done")));
        assert_eq!(ticket_number(&ticket(None, "todo")), "#12");
        let mut t = ticket(None, "todo");
        t.github_number = Some(214);
        assert_eq!(ticket_number(&t), "#214");
        t.github_number = None;
        t.key = "abc".into();
        assert_eq!(ticket_number(&t), "abc");
        let (dev, test) = split_flows(&["game-code".into(), "game-test-code".into()]);
        assert_eq!((dev.len(), test.len()), (1, 1));
    }
}
