//! Feed rendering: messages, tool cards, sub-agents, todo checklists and question forms.
use super::model::{self, Ask, Node, QuestionCard, ToolCard};
use super::pics::Pics;
use super::style::View;
use crate::realtime::summarise_tool;
use egui::{CollapsingHeader, RichText, Ui};
use egui_commonmark::{CommonMarkCache, CommonMarkViewer};
use egui_phosphor::regular as ph;
use serde_json::Value;

const MAX_INPUT: usize = 3000;
const MAX_RESULT: usize = 4000;

fn clip(s: &str, max: usize) -> String {
    if s.chars().count() > max {
        format!("{}…", s.chars().take(max).collect::<String>())
    } else {
        s.to_string()
    }
}

pub struct Cx<'a> {
    pub v: &'a View,
    pub pics: &'a mut Pics,
    pub md: &'a mut CommonMarkCache,
    /// Reply bodies produced by forms, sent by the caller.
    pub replies: Vec<Value>,
}

pub fn node(ui: &mut Ui, cx: &mut Cx, n: &mut Node, salt: &str) {
    let v = cx.v;
    match n {
        Node::User(t) => v.bubble(ui, true, 0.85, v.user, |ui| linked_text(ui, v, t)),
        Node::Text(t) => {
            let md = autolink(t);
            v.bubble(ui, false, 0.95, v.card, |ui| {
                CommonMarkViewer::new().show(ui, cx.md, &md);
            })
        }
        Node::Thinking(t) => {
            CollapsingHeader::new(v.dim(format!("{} Réflexion", ph::BRAIN)))
                .id_salt((salt, "think"))
                .default_open(false)
                .show(ui, |ui| {
                    ui.add(
                        egui::Label::new(v.txt(t.as_str()).italics().color(v.dim)).selectable(true),
                    );
                });
        }
        Node::Tool(t) => tool(ui, cx, t, salt),
        Node::Question(q) if q.answered => question(ui, cx, q, salt),
        Node::Question(q) => v.card(ui, v.warn, v.card, |ui| question(ui, cx, q, salt)),
        Node::TurnEnd { error, text } => {
            if *error {
                v.card(ui, v.red, v.card, |ui| {
                    ui.label(
                        v.txt(format!("{} Tour en erreur {}", ph::WARNING, text))
                            .color(v.red),
                    );
                });
            } else {
                ui.vertical_centered(|ui| ui.label(v.dim("— tour terminé —")));
            }
        }
        Node::Image(path) => cx.pics.thumb(ui, path),
        Node::Notice(t) => {
            ui.label(v.dim(t.as_str()).color(v.amber));
        }
    }
}

fn status(ui: &mut Ui, v: &View, t: &ToolCard) {
    match &t.result {
        Some((_, true)) => ui.label(RichText::new(ph::X_CIRCLE).size(v.size).color(v.red)),
        Some((_, false)) => ui.label(RichText::new(ph::CHECK_CIRCLE).size(v.size).color(v.green)),
        None if t.stale => ui.label(RichText::new(ph::CIRCLE_DASHED).size(v.size).color(v.dim)),
        None => ui.add(egui::Spinner::new().size(v.size)),
    };
}

fn tool(ui: &mut Ui, cx: &mut Cx, t: &mut ToolCard, salt: &str) {
    let v = cx.v;
    let err = matches!(t.result, Some((_, true)));
    let sub = t.is_subagent();
    let col = if err {
        v.red
    } else if sub {
        v.violet
    } else {
        v.amber
    };
    let salt = format!("{salt}/{}", t.id);
    let todo = t.name == "TodoWrite";
    let has_body = !todo || !t.children.is_empty();
    let mut draw = |ui: &mut Ui| {
        let header = |ui: &mut Ui| {
            status(ui, v, t);
            if sub {
                let kind = t
                    .input
                    .get("subagent_type")
                    .and_then(Value::as_str)
                    .unwrap_or("agent");
                let desc = t
                    .input
                    .get("description")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                ui.label(
                    v.txt(format!("{} Sous-agent {kind}", ph::ROBOT))
                        .color(col)
                        .strong(),
                );
                ui.label(v.dim(clip(desc, 140)));
            } else {
                ui.label(v.txt(format!("{} {}", ph::WRENCH, t.name)).color(col));
                let summary = summarise_tool(&t.name, Some(&t.input));
                ui.label(
                    v.dim(
                        summary
                            .strip_prefix(&t.name)
                            .map_or(summary.as_str(), |s| s.trim_start_matches(" · ")),
                    ),
                );
            }
        };
        if has_body {
            let id = ui.make_persistent_id((&salt, "tool"));
            egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, false)
                .show_header(ui, header)
                .body(|ui| {
                    if !todo {
                        let pretty = serde_json::to_string_pretty(&t.input).unwrap_or_default();
                        ui.label(v.dim("Entrée"));
                        ui.add(egui::Label::new(v.mono(clip(&pretty, MAX_INPUT))).selectable(true));
                        if let Some((r, e)) = &t.result {
                            ui.label(v.dim(if *e {
                                "Résultat (erreur)"
                            } else {
                                "Résultat"
                            }));
                            ui.add(egui::Label::new(v.mono(clip(r, MAX_RESULT))).selectable(true));
                        }
                    }
                    for (i, c) in t.children.iter_mut().enumerate() {
                        node(ui, cx, c, &format!("{salt}/{i}"));
                    }
                });
        } else {
            ui.horizontal_wrapped(header);
        }
        if todo {
            todos(ui, v, &t.input);
        }
        if !t.images.is_empty() {
            ui.horizontal_wrapped(|ui| {
                for path in &t.images {
                    cx.pics.thumb(ui, path);
                }
            });
        }
    };
    if sub {
        ui.indent("sub", draw);
    } else {
        draw(ui);
    }
}

fn todos(ui: &mut Ui, v: &View, input: &Value) {
    for item in input
        .get("todos")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let text = item
            .get("content")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let (icon, col) = match item.get("status").and_then(Value::as_str) {
            Some("completed") => (ph::CHECK_SQUARE, v.green),
            Some("in_progress") => (ph::ARROW_CIRCLE_RIGHT, v.amber),
            _ => (ph::SQUARE, v.dim),
        };
        ui.label(v.txt(format!("{icon}  {text}")).color(col));
    }
}

/// A question card: the form while pending, a one-line recap once answered.
pub fn question(ui: &mut Ui, cx: &mut Cx, q: &mut QuestionCard, salt: &str) {
    let v = cx.v;
    if q.answered {
        let recap: Vec<String> = q
            .asks
            .iter()
            .map(|a| format!("{} → {}", a.question, model::ask_answer(a)))
            .collect();
        ui.label(v.dim(format!("{} Répondu : {}", ph::CHECK, recap.join(" ; "))));
        return;
    }
    let qid = q.id.clone();
    ui.push_id((salt, qid), |ui| {
        if let Some(detail) = model::permission_of(q) {
            ui.label(
                v.txt(format!(
                    "{} L'agent demande l'autorisation d'utiliser un outil.",
                    ph::SHIELD_WARNING
                ))
                .color(v.warn),
            );
            if !detail.is_empty() {
                ui.add(egui::Label::new(v.mono(detail)).wrap());
            }
            let question = q.asks[0].question.clone();
            ui.horizontal(|ui| {
                if ui.button(v.txt("Autoriser")).clicked() {
                    cx.replies.push(model::permission_body(&question, true));
                    q.answered = true;
                }
                if ui.button(v.txt("Refuser")).clicked() {
                    cx.replies.push(model::permission_body(&question, false));
                    q.answered = true;
                }
            });
            return;
        }
        ui.label(
            v.txt(format!("{} L'agent attend votre réponse", ph::QUESTION))
                .color(v.warn)
                .strong(),
        );
        for (i, a) in q.asks.iter_mut().enumerate() {
            ui.push_id(i, |ui| ask(ui, v, a));
        }
        if ui
            .add_enabled(
                model::question_ready(q),
                egui::Button::new(v.txt("Envoyer la réponse")),
            )
            .clicked()
        {
            cx.replies.push(model::answers_body(q));
            q.answered = true;
        }
    });
}

fn ask(ui: &mut Ui, v: &View, a: &mut Ask) {
    ui.add_space(4.0);
    if !a.header.is_empty() {
        ui.label(v.dim(a.header.as_str()));
    }
    ui.label(v.txt(a.question.as_str()).strong());
    for i in 0..a.options.len() {
        let (label, desc) = (a.options[i].label.clone(), a.options[i].description.clone());
        if a.multi {
            ui.checkbox(&mut a.picked[i], v.txt(label));
        } else if ui.radio(a.picked[i], v.txt(label)).clicked() {
            a.picked.iter_mut().for_each(|p| *p = false);
            a.picked[i] = true;
        }
        if !desc.is_empty() {
            ui.horizontal(|ui| {
                ui.add_space(28.0);
                ui.add(egui::Label::new(v.dim(desc)).wrap());
            });
        }
    }
    ui.horizontal(|ui| {
        ui.label(v.txt("Autre :"));
        ui.add(
            egui::TextEdit::singleline(&mut a.other)
                .desired_width(f32::INFINITY)
                .font(egui::TextStyle::Body),
        );
    });
}

/// Byte ranges of bare `http(s)://` URLs in `line`, skipping inline code and
/// URLs already part of markdown/autolink syntax.
fn url_ranges(line: &str) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let (mut i, mut code) = (0, false);
    while i < line.len() {
        let rest = &line[i..];
        let c = rest.chars().next().unwrap();
        if c == '`' {
            code = !code;
        } else if !code && (rest.starts_with("http://") || rest.starts_with("https://")) {
            let prev = line[..i].chars().next_back();
            if prev.is_none_or(|p| !p.is_alphanumeric() && !"([<\"'=/".contains(p)) {
                let mut end = i + rest
                    .find(|c: char| c.is_whitespace() || "<>`".contains(c))
                    .unwrap_or(rest.len());
                while line[..end].ends_with(['.', ',', ';', ':', '!', '?', ')', ']']) {
                    end -= 1;
                }
                if end > i + 8 {
                    out.push((i, end));
                    i = end;
                    continue;
                }
            }
        }
        i += c.len_utf8();
    }
    out
}

/// Wraps bare URLs in `<...>` so the markdown viewer renders them as links.
fn autolink(md: &str) -> String {
    let mut fence = false;
    let mut out = String::with_capacity(md.len());
    for (n, line) in md.split('\n').enumerate() {
        if n > 0 {
            out.push('\n');
        }
        if line.trim_start().starts_with("```") || line.trim_start().starts_with("~~~") {
            fence = !fence;
        }
        if fence || line.starts_with("    ") {
            out.push_str(line);
            continue;
        }
        let mut last = 0;
        for (a, b) in url_ranges(line) {
            out.push_str(&line[last..a]);
            out.push_str(&format!("<{}>", &line[a..b]));
            last = b;
        }
        out.push_str(&line[last..]);
    }
    out
}

/// Plain selectable text where bare URLs are clickable; keeps line breaks.
fn linked_text(ui: &mut Ui, v: &View, t: &str) {
    for line in t.split('\n') {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let mut last = 0;
            for (a, b) in url_ranges(line) {
                if a > last {
                    ui.add(egui::Label::new(v.txt(&line[last..a])).selectable(true));
                }
                ui.hyperlink_to(v.txt(&line[a..b]), &line[a..b]);
                last = b;
            }
            if last < line.len() || line.is_empty() {
                ui.add(egui::Label::new(v.txt(&line[last..])).selectable(true));
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::autolink;

    #[test]
    fn autolink_bare_urls_only() {
        assert_eq!(
            autolink("voir https://a.io/x?y=1."),
            "voir <https://a.io/x?y=1>."
        );
        assert_eq!(
            autolink("[l](https://a.io) <https://b.io> `https://c.io`"),
            "[l](https://a.io) <https://b.io> `https://c.io`"
        );
        assert_eq!(
            autolink("```\nhttps://a.io\n```\nhttp://z.io"),
            "```\nhttps://a.io\n```\n<http://z.io>"
        );
    }
}
