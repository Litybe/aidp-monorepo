//! Pure model of a graphical session: daemon event JSON -> feed of nodes (with sub-agent nesting) and the request bodies.
use serde_json::{json, Value};

/// Slash commands, skills, MCP servers and agents announced by the `System` event.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Caps {
    pub commands: Vec<String>,
    pub mcp: Vec<(String, String)>,
    /// Skills/commands/MCP from `GET /sessions/:id/commands`.
    pub slash_items: Vec<SlashItem>,
    pub agents: Vec<String>,
    pub model: Option<String>,
}

/// One `/` completion entry; `kind` is `skill`, `command` or `mcp`.
#[derive(Clone, Debug, Default, PartialEq, serde::Deserialize)]
pub struct SlashItem {
    pub name: String,
    pub kind: String,
    #[serde(default)]
    pub description: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Opt {
    pub label: String,
    pub description: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ask {
    pub question: String,
    pub header: String,
    pub options: Vec<Opt>,
    pub multi: bool,
    pub picked: Vec<bool>,
    pub other: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct QuestionCard {
    pub id: String,
    pub asks: Vec<Ask>,
    pub answered: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ToolCard {
    pub id: String,
    pub name: String,
    pub input: Value,
    /// (text, is_error) once the result arrived.
    pub result: Option<(String, bool)>,
    /// Loaded from history without a result: shown as finished, not running.
    pub stale: bool,
    /// Local image files the tool produced (daemon `image` events).
    pub images: Vec<String>,
    pub children: Vec<Node>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    User(String),
    Text(String),
    Thinking(String),
    Tool(ToolCard),
    Question(QuestionCard),
    TurnEnd {
        error: bool,
        text: String,
    },
    Notice(String),
    /// A local image file cited outside any tool card.
    Image(String),
}

#[derive(Default)]
pub struct Feed {
    pub nodes: Vec<Node>,
    pub caps: Caps,
    pub provider_session_id: Option<String>,
}

fn s(v: &Value, k: &str) -> String {
    v.get(k)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

/// A list entry that is a bare string or an object with a `name`.
fn names(v: Option<&Value>) -> Vec<String> {
    v.and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|e| e.as_str().or_else(|| e.get("name").and_then(Value::as_str)))
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

fn find_tool<'a>(nodes: &'a mut [Node], id: &str) -> Option<&'a mut ToolCard> {
    for n in nodes.iter_mut() {
        if let Node::Tool(t) = n {
            if t.id == id {
                return Some(t);
            }
            if let Some(f) = find_tool(&mut t.children, id) {
                return Some(f);
            }
        }
    }
    None
}

fn find_question(nodes: &mut [Node], pending_only: bool) -> Option<&mut QuestionCard> {
    for n in nodes.iter_mut() {
        match n {
            Node::Question(q) if !pending_only || !q.answered => return Some(q),
            Node::Tool(t) => {
                if let Some(q) = find_question(&mut t.children, pending_only) {
                    return Some(q);
                }
            }
            _ => {}
        }
    }
    None
}

fn exists_question(nodes: &[Node], id: &str) -> bool {
    nodes.iter().any(|n| match n {
        Node::Question(q) => q.id == id,
        Node::Tool(t) => exists_question(&t.children, id),
        _ => false,
    })
}

fn seal(nodes: &mut [Node]) {
    for n in nodes {
        match n {
            Node::Tool(t) => {
                t.stale = true;
                seal(&mut t.children);
            }
            Node::Question(q) => q.answered = true,
            _ => {}
        }
    }
}

fn parse_asks(v: Option<&Value>) -> Vec<Ask> {
    v.and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .map(|q| {
                    let options: Vec<Opt> = q
                        .get("options")
                        .and_then(Value::as_array)
                        .map(|o| {
                            o.iter()
                                .map(|o| Opt {
                                    label: s(o, "label"),
                                    description: s(o, "description"),
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    Ask {
                        question: s(q, "question"),
                        header: s(q, "header"),
                        multi: q
                            .get("multiSelect")
                            .and_then(Value::as_bool)
                            .unwrap_or(false),
                        picked: vec![false; options.len()],
                        options,
                        other: String::new(),
                    }
                })
                .collect()
        })
        .unwrap_or_default()
}

impl Feed {
    fn push(&mut self, parent: Option<&str>, node: Node) {
        let target = match parent.and_then(|p| find_tool(&mut self.nodes, p)) {
            Some(t) => &mut t.children,
            None => &mut self.nodes,
        };
        match (target.last_mut(), node) {
            (Some(Node::Text(prev)), Node::Text(next))
            | (Some(Node::Thinking(prev)), Node::Thinking(next)) => prev.push_str(&next),
            (_, node) => target.push(node),
        }
    }

    /// Applies one recorded session event (`kind` snake_case or camelCase).
    pub fn apply(&mut self, ev: &Value) {
        let kind = s(ev, "kind").replace('_', "").to_lowercase();
        let parent = ev
            .get("parentToolUseId")
            .and_then(Value::as_str)
            .filter(|p| !p.is_empty());
        let text = s(ev, "text");
        match kind.as_str() {
            "text" if !text.is_empty() => self.push(parent, Node::Text(text)),
            "thinking" if !text.is_empty() => self.push(parent, Node::Thinking(text)),
            "usermessage" if !text.is_empty() => self.push(None, Node::User(text)),
            "tooluse" => {
                let card = ToolCard {
                    id: s(ev, "toolUseId"),
                    name: s(ev, "name"),
                    input: ev.get("input").cloned().unwrap_or(Value::Null),
                    ..Default::default()
                };
                self.push(parent, Node::Tool(card));
            }
            "toolresult" => {
                let content = match ev.get("content") {
                    Some(Value::String(c)) => c.clone(),
                    Some(Value::Null) | None => String::new(),
                    Some(o) => o.to_string(),
                };
                let err = ev.get("isError").and_then(Value::as_bool).unwrap_or(false);
                if let Some(t) = find_tool(&mut self.nodes, &s(ev, "toolUseId")) {
                    t.result = Some((content, err));
                }
            }
            "image" => {
                let path = s(ev, "path");
                if path.is_empty() {
                    return;
                }
                match find_tool(&mut self.nodes, &s(ev, "toolUseId")) {
                    Some(t) if !t.id.is_empty() => {
                        if !t.images.contains(&path) {
                            t.images.push(path);
                        }
                    }
                    _ => self.push(parent, Node::Image(path)),
                }
            }
            "question" => {
                let id = s(ev, "toolUseId");
                if !exists_question(&self.nodes, &id) {
                    let card = QuestionCard {
                        id,
                        asks: parse_asks(ev.get("questions")),
                        answered: false,
                    };
                    self.push(parent, Node::Question(card));
                }
            }
            "turnend" => {
                let error = ev.get("isError").and_then(Value::as_bool).unwrap_or(false);
                let text = if error {
                    [s(ev, "result"), s(ev, "subtype")]
                        .into_iter()
                        .find(|t| !t.is_empty())
                        .unwrap_or_default()
                } else {
                    String::new()
                };
                self.push(None, Node::TurnEnd { error, text });
            }
            "error" => self.push(None, Node::Notice(s(ev, "message"))),
            "system" => self.apply_system(ev),
            _ => {}
        }
    }

    fn apply_system(&mut self, ev: &Value) {
        let src = ev.get("capabilities").unwrap_or(ev);
        let mut commands = names(src.get("slashCommands"));
        commands.extend(names(src.get("skills")));
        if !commands.is_empty() {
            commands.sort();
            commands.dedup();
            self.caps.commands = commands;
        }
        if let Some(a) = src.get("mcpServers").and_then(Value::as_array) {
            self.caps.mcp = a
                .iter()
                .filter_map(|e| match e {
                    Value::String(n) => Some((n.clone(), String::new())),
                    _ => Some((e.get("name")?.as_str()?.to_string(), s(e, "status"))),
                })
                .collect();
        }
        let agents = names(src.get("agents"));
        if !agents.is_empty() {
            self.caps.agents = agents;
        }
        if let Some(m) = ev
            .get("model")
            .and_then(Value::as_str)
            .filter(|m| !m.is_empty())
        {
            self.caps.model = Some(m.to_string());
        }
        if let Some(id) = ev
            .get("sessionId")
            .and_then(Value::as_str)
            .filter(|i| !i.is_empty())
        {
            self.provider_session_id = Some(id.to_string());
        }
    }

    /// History: events before this session; their tools and questions are over.
    pub fn apply_history(&mut self, events: &[Value]) {
        let mut old = Feed::default();
        for e in events {
            old.apply(e);
        }
        seal(&mut old.nodes);
        old.nodes.append(&mut self.nodes);
        self.nodes = old.nodes;
        if self.caps == Caps::default() {
            self.caps = old.caps;
        }
        if self.provider_session_id.is_none() {
            self.provider_session_id = old.provider_session_id;
        }
    }

    pub fn pending_question(&mut self) -> Option<&mut QuestionCard> {
        find_question(&mut self.nodes, true)
    }

    pub fn has_pending_question(&self) -> bool {
        fn pend(nodes: &[Node]) -> bool {
            nodes.iter().any(|n| match n {
                Node::Question(q) => !q.answered,
                Node::Tool(t) => pend(&t.children),
                _ => false,
            })
        }
        pend(&self.nodes)
    }

    pub fn has_running_tool(&self) -> bool {
        fn run(nodes: &[Node]) -> bool {
            nodes.iter().any(|n| matches!(n, Node::Tool(t) if (t.result.is_none() && !t.stale) || run(&t.children)))
        }
        run(&self.nodes)
    }
}

impl ToolCard {
    pub fn is_subagent(&self) -> bool {
        matches!(self.name.as_str(), "Agent" | "Task")
    }
    #[cfg(test)]
    pub fn count_children(&self) -> usize {
        self.children
            .iter()
            .map(|c| {
                1 + if let Node::Tool(t) = c {
                    t.count_children()
                } else {
                    0
                }
            })
            .sum()
    }
}

/// The permission prompt the daemon relays as a one-question card: `Allow this <provider> action?`.
pub fn permission_of(q: &QuestionCard) -> Option<String> {
    let [a] = q.asks.as_slice() else { return None };
    (a.question.starts_with("Allow this ") && a.question.ends_with(" action?")).then(|| {
        let d = a
            .options
            .iter()
            .find(|o| o.label == "Allow")
            .map_or("", |o| o.description.as_str());
        d.chars().take(600).collect()
    })
}

pub fn ask_answer(a: &Ask) -> String {
    let mut parts: Vec<&str> = a
        .options
        .iter()
        .zip(&a.picked)
        .filter(|(_, p)| **p)
        .map(|(o, _)| o.label.as_str())
        .collect();
    if !a.other.trim().is_empty() {
        parts.push(a.other.trim());
    }
    parts.join(", ")
}

pub fn question_ready(q: &QuestionCard) -> bool {
    q.asks.iter().all(|a| !ask_answer(a).is_empty())
}

/// Reply body of a filled-in question card (same shape as Studio).
pub fn answers_body(q: &QuestionCard) -> Value {
    let map: serde_json::Map<String, Value> = q
        .asks
        .iter()
        .map(|a| (a.question.clone(), json!({ "answer": ask_answer(a) })))
        .collect();
    json!({ "answers": map })
}

pub fn permission_body(question: &str, allow: bool) -> Value {
    json!({ "answers": { question: { "answer": if allow { "Allow" } else { "Deny" } } } })
}

pub fn text_body(text: &str) -> Value {
    json!({ "text": text })
}

pub struct StartArgs<'a> {
    pub project_id: &'a str,
    pub prompt: &'a str,
    pub cwd: &'a str,
    pub provider: &'a str,
    pub model: Option<&'a str>,
    pub effort: Option<&'a str>,
    pub permission_mode: &'a str,
    pub resume: Option<&'a str>,
    pub title: &'a str,
}

/// `POST /sessions` body: a Studio-style chat, resuming the provider session when there is one.
pub fn start_body(a: &StartArgs) -> Value {
    let mut b = json!({
        "projectId": a.project_id,
        "prompt": a.prompt,
        "origin": { "kind": "studio-chat" },
        "autoClose": false,
        "permissionMode": a.permission_mode,
        "workspace": { "kind": "path", "path": a.cwd },
    });
    let o = b.as_object_mut().expect("object");
    if !a.provider.is_empty() {
        o.insert("provider".into(), json!(a.provider));
    }
    if a.project_id.is_empty() {
        o.remove("projectId");
    }
    if let Some(m) = a.model.filter(|m| !m.is_empty()) {
        o.insert("model".into(), json!(m));
    }
    if let Some(e) = a.effort.filter(|e| !e.is_empty()) {
        o.insert("effort".into(), json!(e));
    }
    if !a.title.is_empty() {
        o.insert("title".into(), json!(a.title));
    }
    if let Some(r) = a.resume {
        o.insert("external".into(), json!(true));
        o.insert("resumeFrom".into(), json!(r));
    }
    b
}

/// Longest registered project path that contains `cwd` (case and separator insensitive).
pub fn project_for<'a>(projects: &'a [(String, String)], cwd: &str) -> Option<&'a str> {
    let norm = |p: &str| {
        let p = p.replace('\\', "/");
        p.strip_prefix("//?/")
            .unwrap_or(&p)
            .trim_end_matches('/')
            .to_lowercase()
    };
    let c = norm(cwd);
    projects
        .iter()
        .filter(|(_, p)| {
            let p = norm(p);
            c == p || c.starts_with(&format!("{p}/"))
        })
        .max_by_key(|(_, p)| p.len())
        .map(|(id, _)| id.as_str())
}

pub fn url_encode(v: &str) -> String {
    v.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_for_handles_verbatim_prefix_and_missing_project() {
        let ps = vec![("p1".to_string(), r"C:\Work\Proj".to_string())];
        assert_eq!(project_for(&ps, r"\\?\c:\work\proj\sub"), Some("p1"));
        assert_eq!(project_for(&ps, r"D:\other"), None);
    }

    fn ev(v: Value) -> Value {
        v
    }

    #[test]
    fn nests_children_and_pairs_results() {
        let mut f = Feed::default();
        f.apply(&ev(
            json!({"kind":"tool_use","toolUseId":"a","name":"Agent","input":{"subagent_type":"x"}}),
        ));
        f.apply(&ev(json!({"kind":"tool_use","toolUseId":"b","name":"Read","input":{},"parentToolUseId":"a"})));
        f.apply(&ev(
            json!({"kind":"text","text":"hi","parentToolUseId":"a"}),
        ));
        f.apply(&ev(
            json!({"kind":"tool_result","toolUseId":"b","content":"ok","isError":false}),
        ));
        assert_eq!(f.nodes.len(), 1);
        let Node::Tool(t) = &f.nodes[0] else { panic!() };
        assert!(t.is_subagent());
        assert_eq!(t.count_children(), 2);
        let Node::Tool(b) = &t.children[0] else {
            panic!()
        };
        assert_eq!(b.result, Some(("ok".into(), false)));
        assert!(f.has_running_tool());
    }

    #[test]
    fn system_caps_and_question_flow() {
        let mut f = Feed::default();
        f.apply(&ev(
            json!({"kind":"system","sessionId":"p1","model":"m","slashCommands":["help"],
            "skills":[{"name":"ponytail"}],"mcpServers":[{"name":"rag","status":"connected"}]}),
        ));
        assert_eq!(f.provider_session_id.as_deref(), Some("p1"));
        assert_eq!(f.caps.commands, vec!["help", "ponytail"]);
        assert_eq!(
            f.caps.mcp,
            vec![("rag".to_string(), "connected".to_string())]
        );
        let q = json!({"kind":"question","toolUseId":"q","questions":[{"question":"Pick?","multiSelect":true,
            "options":[{"label":"A","description":"da"},{"label":"B"}]}]});
        f.apply(&q);
        f.apply(&q);
        assert_eq!(f.nodes.len(), 1);
        let card = f.pending_question().unwrap();
        assert!(!question_ready(card));
        card.asks[0].picked = vec![true, true];
        card.asks[0].other = "C".into();
        assert_eq!(
            answers_body(card),
            json!({"answers":{"Pick?":{"answer":"A, B, C"}}})
        );
        card.answered = true;
        assert!(f.pending_question().is_none());
    }

    #[test]
    fn history_is_sealed_and_prepended() {
        let mut f = Feed::default();
        f.apply(&ev(json!({"kind":"user_message","text":"new"})));
        f.apply_history(&[
            ev(json!({"kind":"tool_use","toolUseId":"t","name":"Bash","input":{}})),
            ev(json!({"kind":"question","toolUseId":"q","questions":[]})),
        ]);
        assert!(matches!(f.nodes[0], Node::Tool(_)));
        assert!(matches!(f.nodes[2], Node::User(_)));
        assert!(!f.has_running_tool());
        assert!(f.pending_question().is_none());
    }

    #[test]
    fn bodies_and_helpers() {
        let b = start_body(&StartArgs {
            project_id: "p",
            prompt: "hi",
            cwd: "C:/x",
            provider: "",
            model: Some("m"),
            effort: None,
            permission_mode: "plan",
            resume: Some("abc"),
            title: "",
        });
        assert_eq!(b["permissionMode"], json!("plan"));
        assert_eq!(b["external"], json!(true));
        assert_eq!(b["resumeFrom"], json!("abc"));
        assert!(b.get("provider").is_none() && b.get("effort").is_none());
        assert_eq!(
            permission_body("Q", false)["answers"]["Q"]["answer"],
            "Deny"
        );
        let ps = vec![
            ("a".to_string(), "C:\\Dev".to_string()),
            ("b".to_string(), "C:\\Dev\\sub".to_string()),
        ];
        assert_eq!(project_for(&ps, "c:/dev/sub/x"), Some("b"));
        assert_eq!(project_for(&ps, "c:/devx"), None);
        assert_eq!(url_encode("C:/a b"), "C%3A%2Fa%20b");
    }

    #[test]
    fn permission_detected() {
        let q = QuestionCard {
            asks: vec![Ask {
                question: "Allow this Claude action?".into(),
                options: vec![Opt {
                    label: "Allow".into(),
                    description: "rm -rf".into(),
                }],
                ..Default::default()
            }],
            ..Default::default()
        };
        assert_eq!(permission_of(&q).as_deref(), Some("rm -rf"));
    }

    #[test]
    fn merges_consecutive_text_and_thinking_chunks() {
        let mut f = Feed::default();
        f.apply(&ev(json!({"kind":"thinking","text":"Let " })));
        f.apply(&ev(json!({"kind":"thinking","text":"me see" })));
        f.apply(&ev(json!({"kind":"text","text":"Agent, C"})));
        f.apply(&ev(json!({"kind":"text","text":"LI de N"})));
        f.apply(&ev(
            json!({"kind":"tool_use","toolUseId":"t1","name":"Read","input":{}}),
        ));
        f.apply(&ev(json!({"kind":"text","text":"Done."})));
        assert_eq!(f.nodes.len(), 4);
        assert!(matches!(&f.nodes[0], Node::Thinking(t) if t == "Let me see"));
        assert!(matches!(&f.nodes[1], Node::Text(t) if t == "Agent, CLI de N"));
        assert!(matches!(&f.nodes[2], Node::Tool(_)));
        assert!(matches!(&f.nodes[3], Node::Text(t) if t == "Done."));
    }
}
