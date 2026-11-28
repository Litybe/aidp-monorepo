//! « Nouveau run » (global) and « Lancer un run… » (one ticket) dialogs, via `Cx::open_run_dialog` /
//! `Cx::open_ticket_run_dialog`. Same POSTs as the React ones.
use crate::actions::ActionState;
use crate::api::{
    keys,
    types::{List, Project, Ticket},
};
use crate::cx::Cx;
use crate::forms::{self, CatalogFlow, CatalogTemplate, TInput, CAT_FLOWS, CAT_TEMPLATES};
use crate::theme;
use crate::ui::{self, Tone};
use egui::{Context, RichText};
use serde_json::Value;
use std::collections::BTreeMap;

pub struct RunDialog {
    /// Some: per-ticket dialog.
    ticket: Option<String>,
    /// Unique per opening: a stale finished action never closes a new dialog.
    id: String,
    sent: bool,
    template: String,
    project: Option<String>,
    track: String,
    values: BTreeMap<String, Value>,
    flow_mode: bool,
    flow: Option<String>,
    force: Option<bool>,
}

impl RunDialog {
    pub fn new(ticket: Option<String>, seq: u64) -> Self {
        RunDialog {
            ticket,
            id: format!("run-dialog:{seq}"),
            sent: false,
            template: String::new(),
            project: None,
            track: "standard".into(),
            values: BTreeMap::new(),
            flow_mode: true,
            flow: None,
            force: None,
        }
    }

    /// True when the dialog must close.
    pub fn show(&mut self, ctx: &Context, cx: &mut Cx) -> bool {
        if let Some(key) = self.ticket.clone() {
            let list = cx.get::<List<Ticket>>(keys::TICKET_LIST, "/tickets").data;
            let t = list
                .as_deref()
                .and_then(|l| l.0.iter().find(|t| t.key == key));
            self.ticket_dialog(ctx, cx, &key, t)
        } else {
            self.global_dialog(ctx, cx)
        }
    }

    /// After a send: close on success (toast + navigate), the error stays in the dialog.
    fn finished(
        &mut self,
        cx: &mut Cx,
        fallback_key: Option<&str>,
        what: &str,
    ) -> Option<ActionState> {
        let st = cx.action_state(&self.id);
        if st == ActionState::Done {
            let reply = cx.actions.take_result(&self.id).unwrap_or(Value::Null);
            let run = reply.get("runId").and_then(Value::as_str);
            cx.toast_ok(&format!(
                "{what}{}",
                run.map_or(String::new(), |r| format!(" ({r})"))
            ));
            let key = reply
                .get("flowKey")
                .and_then(Value::as_str)
                .or(fallback_key);
            if let Some(k) = key {
                cx.open_issue(k);
            }
            return None;
        }
        Some(st)
    }

    fn error_ui(ui: &mut egui::Ui, st: &ActionState) {
        if let ActionState::Failed(e) = st {
            let text = if e.is_not_found() {
                "Lancement manuel : bientôt disponible".to_string()
            } else {
                e.to_string()
            };
            ui.colored_label(Tone::Danger.color(), text);
        }
    }

    fn global_dialog(&mut self, ctx: &Context, cx: &mut Cx) -> bool {
        let templates = cx.get::<List<CatalogTemplate>>(CAT_TEMPLATES, "/catalog/templates");
        let projects = cx.get::<List<Project>>(keys::PROJECTS, "/projects").data;
        let mut close = false;
        let mut send = None;
        if self.sent {
            match self.finished(cx, None, "Run lancé") {
                None => return true,
                Some(ActionState::Pending) => {}
                Some(_) => self.sent = false,
            }
        }
        let st = cx.action_state(&self.id);
        let resp = egui::Modal::new(egui::Id::new("run-dialog"))
            .frame(crate::ui::modal_frame(ctx))
            .show(ctx, |ui| {
                ui.set_width(440.0_f32.min(ctx.screen_rect().width() - 32.0));
                crate::ui::modal_title(ui, "Nouveau run");
                ui.add_space(theme::GAP);
                let list = templates.data.as_deref().map(|l| &l.0[..]);
                let Some(list) = list else {
                    if templates.error.is_some() {
                        ui::muted(ui, "Lancement manuel : bientôt disponible");
                    } else {
                        ui::muted(ui, "Chargement…");
                    }
                    close = ui.button("Annuler").clicked();
                    return;
                };
                let Some(sel) = list.iter().find(|t| t.id == self.template).or(list.first()) else {
                    ui::muted(ui, "Aucun pipeline.");
                    close = ui.button("Annuler").clicked();
                    return;
                };
                let sel_id = sel.id.clone();
                let inputs = forms::inputs_of(&sel.inputs);
                ui.label("Pipeline *");
                egui::ComboBox::from_id_salt("rd-template")
                    .width(380.0_f32.min(ui.available_width()))
                    .selected_text(sel.name.clone().unwrap_or(sel_id.clone()))
                    .show_ui(ui, |ui| {
                        for t in list {
                            if ui
                                .selectable_label(
                                    t.id == sel_id,
                                    t.name.as_deref().unwrap_or(&t.id),
                                )
                                .clicked()
                            {
                                self.template = t.id.clone();
                                self.values.clear();
                            }
                        }
                    });
                let plist = projects.as_deref().map_or(&[][..], |l| &l.0[..]);
                let project = self
                    .project
                    .clone()
                    .or_else(|| {
                        cx.project
                            .clone()
                            .filter(|p| plist.iter().any(|x| &x.id == p))
                    })
                    .or_else(|| plist.first().map(|p| p.id.clone()))
                    .unwrap_or_default();
                ui.label("Projet");
                egui::ComboBox::from_id_salt("rd-project")
                    .width(380.0_f32.min(ui.available_width()))
                    .selected_text(
                        plist
                            .iter()
                            .find(|p| p.id == project)
                            .map_or("— par défaut —", |p| p.name.as_str()),
                    )
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_label(project.is_empty(), "— par défaut —")
                            .clicked()
                        {
                            self.project = Some(String::new());
                        }
                        for p in plist {
                            if ui.selectable_label(p.id == project, &p.name).clicked() {
                                self.project = Some(p.id.clone());
                            }
                        }
                    });
                track_ui(ui, &mut self.track, "rd-track");
                for i in &inputs {
                    input_ui(ui, i, &mut self.values);
                }
                let body = forms::build_inputs(&inputs, &self.values);
                let missing = forms::missing_required(&inputs, &body);
                Self::error_ui(ui, &st);
                ui.add_space(theme::GAP);
                ui::modal_footer(ui, |ui| {
                    let pending = st == ActionState::Pending;
                    let label = if pending { "Envoi…" } else { "Lancer" };
                    if ui
                        .add_enabled(
                            !pending && !missing,
                            egui::Button::new(
                                RichText::new(label)
                                    .color(theme::get().on_accent)
                                    .font(theme::bold(13.0)),
                            )
                            .fill(theme::get().accent),
                        )
                        .clicked()
                    {
                        send = Some(forms::global_run_body(&sel_id, &project, &self.track, body));
                    }
                    close = ui::ghost_button(ui, "Annuler").clicked();
                });
            });
        if let Some(body) = send {
            self.sent = true;
            cx.post(&self.id, "/runs/start", Some(body), None);
        }
        close || resp.should_close()
    }

    fn ticket_dialog(
        &mut self,
        ctx: &Context,
        cx: &mut Cx,
        key: &str,
        ticket: Option<&Ticket>,
    ) -> bool {
        let flows = cx
            .get::<List<CatalogFlow>>(CAT_FLOWS, "/catalog/flows")
            .data;
        let templates = cx
            .get::<List<CatalogTemplate>>(CAT_TEMPLATES, "/catalog/templates")
            .data;
        let routing = cx
            .get::<Value>(&keys::settings("routing"), "/settings/routing")
            .data;
        let budget = cx
            .get::<Value>(&keys::settings("budget"), "/settings/budget")
            .data;
        let paused = cx
            .get::<crate::api::types::DispatcherState>(keys::DISPATCHER, "/dispatcher")
            .data
            .is_some_and(|d| d.paused);
        if self.sent {
            match self.finished(cx, Some(key), &format!("Run lancé pour {key}")) {
                None => return true,
                Some(ActionState::Pending) => {}
                Some(_) => self.sent = false,
            }
        }
        let st = cx.action_state(&self.id);
        let flow_ids: Vec<String> = flows
            .as_deref()
            .map(|l| l.0.iter().map(|f| f.id.clone()).collect())
            .unwrap_or_default();
        let (dev, test) = forms::split_flows(&flow_ids);
        let tlist = templates.as_deref().map_or(&[][..], |l| &l.0[..]);
        let name_of = |id: &str| -> String {
            flows
                .as_deref()
                .and_then(|l| l.0.iter().find(|f| f.id == id))
                .and_then(|f| f.name.clone())
                .unwrap_or_else(|| id.to_string())
        };
        let (number, route, not_ready) =
            ticket.map_or((key.to_string(), "code".to_string(), false), |t| {
                (
                    forms::ticket_number(t),
                    forms::route_of(t),
                    forms::not_ready(t),
                )
            });
        let routed = ticket.map_or(String::new(), |t| {
            forms::routed_flow(
                t.service.as_deref(),
                &route,
                routing.as_deref().unwrap_or(&Value::Null),
            )
        });
        let flow = self.flow.clone().unwrap_or(routed);
        let template = if self.template.is_empty() {
            tlist.first().map(|t| t.id.clone()).unwrap_or_default()
        } else {
            self.template.clone()
        };
        let force = self.force.unwrap_or(not_ready || paused);
        let cap = budget.as_deref().map_or(0.0, |b| {
            let pt = b.pointer("/budget/per_ticket");
            let n = |k: &str| {
                pt.and_then(|p| p.get(k))
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0)
            };
            if n(&route) > 0.0 {
                n(&route)
            } else {
                n("default")
            }
        });
        let why = match (not_ready, paused) {
            (true, true) => "Ticket bloqué ou non prêt, et dispatcher en pause : sans « Forcer », le lancement est refusé.",
            (true, false) => "Ticket bloqué ou non prêt : sans « Forcer », le lancement est refusé.",
            (false, true) => "Dispatcher en pause : sans « Forcer », le lancement est refusé.",
            _ => "",
        };
        let mut close = false;
        let mut send = None;
        let resp = egui::Modal::new(egui::Id::new("run-dialog"))
            .frame(crate::ui::modal_frame(ctx))
            .show(ctx, |ui| {
                ui.set_width(440.0_f32.min(ctx.screen_rect().width() - 32.0));
                crate::ui::modal_title(ui, &format!("Lancer un run — {number}"));
                if let Some(t) = ticket {
                    ui::muted(ui, &t.summary);
                }
                ui.add_space(theme::GAP);
                ui.horizontal(|ui| {
                    ui.radio_value(&mut self.flow_mode, true, "Flow");
                    ui.radio_value(&mut self.flow_mode, false, "Pipeline seul");
                });
                if self.flow_mode {
                    ui.label("Flow *");
                    egui::ComboBox::from_id_salt("rd-flow")
                        .width(380.0_f32.min(ui.available_width()))
                        .selected_text(if flow.is_empty() {
                            "— choisir —".into()
                        } else {
                            name_of(&flow)
                        })
                        .show_ui(ui, |ui| {
                            for id in &dev {
                                if ui.selectable_label(*id == flow, name_of(id)).clicked() {
                                    self.flow = Some(id.clone());
                                }
                            }
                            if !test.is_empty() {
                                ui.separator();
                                ui::muted(ui, forms::TEST_FLOWS_LABEL);
                                for id in &test {
                                    if ui.selectable_label(*id == flow, name_of(id)).clicked() {
                                        self.flow = Some(id.clone());
                                    }
                                }
                            }
                        });
                } else {
                    ui.label("Pipeline *");
                    egui::ComboBox::from_id_salt("rd-template")
                        .width(380.0_f32.min(ui.available_width()))
                        .selected_text(template.clone())
                        .show_ui(ui, |ui| {
                            for t in tlist {
                                if ui
                                    .selectable_label(
                                        t.id == template,
                                        t.name.as_deref().unwrap_or(&t.id),
                                    )
                                    .clicked()
                                {
                                    self.template = t.id.clone();
                                }
                            }
                        });
                }
                track_ui(ui, &mut self.track, "rd-track");
                let mut f = force;
                if ui.checkbox(&mut f, "Forcer").changed() {
                    self.force = Some(f);
                }
                if !why.is_empty() {
                    ui.colored_label(Tone::Warn.color(), why);
                }
                if cap > 0.0 {
                    ui::muted(
                        ui,
                        &format!(
                            "Plafond de la route {route} : {} tokens par ticket.",
                            crate::format::tokens(cap)
                        ),
                    );
                }
                Self::error_ui(ui, &st);
                ui.add_space(theme::GAP);
                ui::modal_footer(ui, |ui| {
                    let target = if self.flow_mode { &flow } else { &template };
                    let pending = st == ActionState::Pending;
                    let label = if pending { "Envoi…" } else { "Lancer" };
                    if ui
                        .add_enabled(
                            !pending && !target.is_empty(),
                            egui::Button::new(
                                RichText::new(label)
                                    .color(theme::get().on_accent)
                                    .font(theme::bold(13.0)),
                            )
                            .fill(theme::get().accent),
                        )
                        .clicked()
                    {
                        send = Some(forms::ticket_run_body(
                            self.flow_mode.then_some(flow.as_str()),
                            &template,
                            &self.track,
                            force,
                        ));
                    }
                    close = ui::ghost_button(ui, "Annuler").clicked();
                });
            });
        if let Some(body) = send {
            self.sent = true;
            cx.post(&self.id, &format!("/tickets/{key}/start"), Some(body), None);
        }
        close || resp.should_close()
    }
}

fn track_ui(ui: &mut egui::Ui, track: &mut String, id: &str) {
    ui.label("Track");
    egui::ComboBox::from_id_salt(id)
        .selected_text(track.as_str())
        .show_ui(ui, |ui| {
            for t in ["standard", "bug"] {
                ui.selectable_value(track, t.to_string(), t);
            }
        });
}

fn input_ui(ui: &mut egui::Ui, i: &TInput, values: &mut BTreeMap<String, Value>) {
    let label = i.label.as_deref().unwrap_or(&i.name);
    let cur = values.get(&i.name).unwrap_or(&i.default).clone();
    if i.kind == "boolean" {
        let mut b = cur == Value::Bool(true);
        if ui.checkbox(&mut b, label).changed() {
            values.insert(i.name.clone(), Value::Bool(b));
        }
        return;
    }
    ui.label(RichText::new(format!(
        "{label}{}",
        if i.required { " *" } else { "" }
    )));
    let mut text = match &cur {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    };
    let changed = if !i.options.is_empty() {
        let mut ch = false;
        egui::ComboBox::from_id_salt(("rd-in", &i.name))
            .width(380.0_f32.min(ui.available_width()))
            .selected_text(if text.is_empty() {
                "—"
            } else {
                text.as_str()
            })
            .show_ui(ui, |ui| {
                for o in std::iter::once(&String::new()).chain(&i.options) {
                    let shown = if o.is_empty() { "—" } else { o.as_str() };
                    if ui.selectable_label(*o == text, shown).clicked() {
                        text = o.clone();
                        ch = true;
                    }
                }
            });
        ch
    } else if i.kind == "text" {
        ui.add(
            egui::TextEdit::multiline(&mut text)
                .desired_rows(3)
                .desired_width(f32::INFINITY),
        )
        .changed()
    } else {
        ui.add(egui::TextEdit::singleline(&mut text).desired_width(f32::INFINITY))
            .changed()
    };
    if changed {
        values.insert(i.name.clone(), Value::String(text));
    }
    if let Some(d) = &i.description {
        ui::muted(ui, d);
    }
}
