//! Feed rendering: messages, tool cards, sub-agents, todo checklists and question forms.
use super::model::{self, Ask, Node, QuestionCard, ToolCard};
use super::pics::Pics;
use super::style::View;
use super::toolview::{input_rows, result_rows, Row, Tone};
use crate::realtime::summarise_tool;
use crate::theme::conv;
use egui::collapsing_header::CollapsingState;
use egui::{RichText, Ui};
use egui_commonmark::{CommonMarkCache, CommonMarkViewer};
use egui_phosphor::regular as ph;
use serde_json::Value;

const MAX_RESULT: usize = 20000;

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
        Node::User(t) => v.bubble(ui, true, 0.8, v.user, |ui| linked_text(ui, v, t)),
        Node::Text(t) => {
            let md = autolink(t);
            CommonMarkViewer::new().show(ui, cx.md, &md);
        }
        Node::Thinking(t) => {
            let id = ui.make_persistent_id((salt, "think"));
            CollapsingState::load_with_default_open(ui.ctx(), id, false)
                .show_header(ui, |ui| {
                    ui.set_min_height(conv::ROW_H);
                    ui.label(mono(v, "Réflexion", conv::INK_MUTED));
                })
                .body(|ui| {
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
                    ui.label(v.ico(&format!("{} Tour en erreur {}", ph::WARNING, text), v.red));
                });
            }
        }
        Node::Image(path) => cx.pics.thumb(ui, path),
        Node::Notice(t) => {
            ui.label(v.dim(t.as_str()).color(v.amber));
        }
    }
}

/// 12 px mono text of a tool row.
fn mono(_v: &View, text: impl Into<String>, color: egui::Color32) -> RichText {
    RichText::new(text)
        .font(conv::font(conv::MONO, 12.0))
        .color(color)
}

/// State of a tool call: a spinner while it runs, else a 6 px dot (green ok, red failed, grey never answered).
fn status(ui: &mut Ui, t: &ToolCard) {
    if t.result.is_none() && !t.stale {
        ui.add(egui::Spinner::new().size(12.0).color(conv::ACCENT));
        return;
    }
    let color = match &t.result {
        Some((_, true)) => conv::ERR,
        Some((_, false)) => conv::OK,
        None => conv::INK_FAINT,
    };
    let (rect, _) = ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover());
    ui.painter().circle_filled(rect.center(), 3.0, color);
}

/// `label  value` lines: a code value in a mono block, a long text wrapped.
fn rows(ui: &mut Ui, v: &View, rows: &[Row], error: bool) {
    for r in rows {
        let color = match r.tone {
            Some(Tone::Ok) => conv::OK,
            Some(Tone::Err) => conv::ERR,
            None if error => conv::ERR,
            None => conv::INK,
        };
        ui.horizontal_top(|ui| {
            if !r.label.is_empty() {
                ui.add(egui::Label::new(mono(v, r.label.as_str(), conv::INK_FAINT)));
            }
            let text = r.text.as_str();
            if r.code {
                egui::Frame::new()
                    .fill(conv::RAISED)
                    .corner_radius(conv::R_SM)
                    .inner_margin(egui::Margin::symmetric(8, 4))
                    .show(ui, |ui| {
                        ui.add(
                            egui::Label::new(mono(v, text, color))
                                .wrap()
                                .selectable(true),
                        );
                    });
            } else {
                ui.add(
                    egui::Label::new(v.txt(text).color(color))
                        .wrap()
                        .selectable(true),
                );
            }
        });
    }
}

/// Input then result of a call, as readable rows.
fn tool_panel(ui: &mut Ui, v: &View, t: &ToolCard) {
    egui::Frame::new()
        .fill(conv::PANEL)
        .stroke(egui::Stroke::new(1.0, conv::LINE))
        .corner_radius(conv::R_SM)
        .inner_margin(egui::Margin::symmetric(12, 6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            rows(ui, v, &input_rows(&t.input), false);
            if let Some((r, e)) = &t.result {
                ui.separator();
                rows(ui, v, &result_rows(&clip(r, MAX_RESULT)), *e);
            }
        });
}

fn tool(ui: &mut Ui, cx: &mut Cx, t: &mut ToolCard, salt: &str) {
    let v = cx.v;
    let err = matches!(t.result, Some((_, true)));
    let sub = t.is_subagent();
    let salt = format!("{salt}/{}", t.id);
    let todo = t.name == "TodoWrite";
    let has_body = !todo || !t.children.is_empty();
    let mut draw = |ui: &mut Ui| {
        let header = |ui: &mut Ui| {
            ui.set_min_height(if sub { 36.0 } else { conv::ROW_H });
            status(ui, t);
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
                ui.label(v.agent_id(kind));
                ui.add(egui::Label::new(v.txt(clip(desc, 140))).truncate());
            } else {
                ui.label(mono(
                    v,
                    t.name.as_str(),
                    if err { conv::ERR } else { conv::INK_MUTED },
                ));
                let summary = summarise_tool(&t.name, Some(&t.input));
                let target = summary
                    .strip_prefix(&t.name)
                    .map_or(summary.as_str(), |s| s.trim_start_matches(" · "));
                ui.add(
                    egui::Label::new(mono(v, target, if err { conv::ERR } else { conv::INK }))
                        .truncate(),
                );
            }
        };
        if has_body {
            let id = ui.make_persistent_id((&salt, "tool"));
            CollapsingState::load_with_default_open(ui.ctx(), id, err)
                .show_header(ui, header)
                .body(|ui| {
                    if !todo {
                        tool_panel(ui, v, t);
                    }
                    for (i, c) in t.children.iter_mut().enumerate() {
                        node(ui, cx, c, &format!("{salt}/{i}"));
                    }
                });
        } else {
            ui.horizontal(header);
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
        egui::Frame::new()
            .fill(conv::PANEL)
            .stroke(egui::Stroke::new(1.0, conv::LINE))
            .corner_radius(conv::R_SM)
            .inner_margin(egui::Margin::symmetric(8, 0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                draw(ui)
            });
    } else {
        draw(ui);
    }
}

/// Whether a tool group is open: the user's choice, else open when a call failed.
pub fn group_open(ui: &Ui, id: egui::Id, failed: usize) -> bool {
    ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(failed > 0)
}

/// `N appels outils` folded line over consecutive plain tool calls; returns whether the group is open.
pub fn tool_group(ui: &mut Ui, id: egui::Id, count: usize, failed: usize, running: usize) -> bool {
    let mut open = group_open(ui, id, failed);
    let (rect, r) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), conv::ROW_H),
        egui::Sense::click(),
    );
    if r.hovered() {
        ui.painter().rect_filled(rect, conv::R_SM, conv::RAISED);
    }
    ui.painter().text(
        egui::pos2(rect.min.x + 8.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        format!(
            "{} {count} appels outils",
            if open {
                ph::CARET_DOWN
            } else {
                ph::CARET_RIGHT
            }
        ),
        conv::font(conv::MONO, 12.0),
        conv::INK_MUTED,
    );
    let note = if failed > 0 {
        format!("{failed} échec{}", if failed > 1 { "s" } else { "" })
    } else if running > 0 {
        format!("{running} en cours")
    } else {
        String::new()
    };
    if !note.is_empty() {
        let col = if failed > 0 {
            conv::ERR
        } else {
            conv::INK_FAINT
        };
        ui.painter().text(
            egui::pos2(r.rect.max.x - 8.0, r.rect.center().y),
            egui::Align2::RIGHT_CENTER,
            note,
            conv::font(conv::MONO, 12.0),
            col,
        );
    }
    if r.clicked() {
        open = !open;
        ui.data_mut(|d| d.insert_temp(id, open));
    }
    open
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
            Some("completed") => (ph::CHECK_SQUARE, conv::OK),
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
                if ui.add(v.primary("Autoriser")).clicked() {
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
                .font(conv::font(conv::SANS_MEDIUM, v.size)),
        );
        for (i, a) in q.asks.iter_mut().enumerate() {
            ui.push_id(i, |ui| ask(ui, v, a));
        }
        if ui
            .add_enabled(model::question_ready(q), v.primary("Envoyer la réponse"))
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
