//! Feed rendering: messages, tool cards, sub-agents, todo checklists and question forms.
use super::model::{self, Ask, Node, QuestionCard, ToolCard};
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
    pub md: &'a mut CommonMarkCache,
    /// Reply bodies produced by forms, sent by the caller.
    pub replies: Vec<Value>,
}

pub fn node(ui: &mut Ui, cx: &mut Cx, n: &mut Node, salt: &str) {
    let v = cx.v;
    match n {
        Node::User(t) => v.card(ui, v.blue, v.user, |ui| {
            ui.add(egui::Label::new(v.txt(t.as_str())).selectable(true));
        }),
        Node::Text(t) => v.card(ui, v.green, v.card, |ui| {
            CommonMarkViewer::new().show(ui, cx.md, t);
        }),
        Node::Thinking(t) => v.card(ui, v.violet, v.card, |ui| {
            CollapsingHeader::new(v.dim(format!("{} Réflexion", ph::BRAIN)))
                .id_salt((salt, "think"))
                .default_open(false)
                .show(ui, |ui| {
                    ui.add(
                        egui::Label::new(v.txt(t.as_str()).italics().color(v.dim)).selectable(true),
                    );
                });
        }),
        Node::Tool(t) => tool(ui, cx, t, salt),
        Node::Question(q) => {
            let bar = if q.answered { v.dim } else { v.warn };
            v.card(ui, bar, v.card, |ui| question(ui, cx, q, salt));
        }
        Node::TurnEnd { error, text } => {
            if *error {
                v.card(ui, v.red, v.card, |ui| {
                    ui.label(
                        v.txt(format!("{} Tour en erreur {}", ph::WARNING, text))
                            .color(v.red),
                    );
                });
            } else {
                ui.label(v.dim("— tour terminé —"));
            }
        }
        Node::Notice(t) => v.card(ui, v.amber, v.card, |ui| {
            ui.label(v.txt(t.as_str()).color(v.amber));
        }),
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
    let bar = if err {
        v.red
    } else if sub {
        v.violet
    } else {
        v.amber
    };
    let salt = format!("{salt}/{}", t.id);
    v.card(ui, bar, v.card, |ui| {
        ui.horizontal_wrapped(|ui| {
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
                ui.label(v.txt(format!("{} Sous-agent {kind}", ph::ROBOT)).strong());
                ui.label(v.txt(clip(desc, 140)));
            } else {
                ui.label(v.txt(format!("{} {}", ph::WRENCH, t.name)).strong());
                let summary = summarise_tool(&t.name, Some(&t.input));
                ui.label(
                    v.dim(
                        summary
                            .strip_prefix(&t.name)
                            .map_or(summary.as_str(), |s| s.trim_start_matches(" · ")),
                    ),
                );
            }
        });
        if t.name == "TodoWrite" {
            todos(ui, v, &t.input);
        }
        if t.name != "TodoWrite" {
            CollapsingHeader::new(v.dim("Détails"))
                .id_salt((&salt, "d"))
                .default_open(false)
                .show(ui, |ui| {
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
                });
        }
        if !t.children.is_empty() {
            let n = t.count_children();
            CollapsingHeader::new(v.dim(format!("Activité du sous-agent ({n})")))
                .id_salt((&salt, "c"))
                .default_open(false)
                .show(ui, |ui| {
                    for (i, c) in t.children.iter_mut().enumerate() {
                        node(ui, cx, c, &format!("{salt}/{i}"));
                    }
                });
        }
    });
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
