//! Input bar: multiline box, send / stop, `/` picker (slash commands + skills) and MCP list.
use super::model::Caps;
use super::style::View;
use egui::{Id, Key, Modifiers, Ui};
use egui_phosphor::regular as ph;

pub enum Act {
    Send(String),
    Interrupt,
}

const PICKER_MAX: usize = 10;

pub fn bar(
    ui: &mut Ui,
    v: &View,
    id: Id,
    text: &mut String,
    caps: &Caps,
    busy: bool,
) -> Option<Act> {
    let mut act = None;
    let mut insert: Option<String> = None;
    // `/fil` with no space yet: filter the picker.
    if let Some(filter) = text
        .strip_prefix('/')
        .filter(|f| !f.contains(char::is_whitespace))
    {
        let f = filter.to_lowercase();
        let hits: Vec<&String> = caps
            .commands
            .iter()
            .filter(|c| c.to_lowercase().contains(&f))
            .take(PICKER_MAX)
            .collect();
        if !hits.is_empty() {
            egui::Frame::new()
                .fill(v.card)
                .corner_radius(8)
                .inner_margin(8)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    for h in hits {
                        if ui.selectable_label(false, v.txt(format!("/{h}"))).clicked() {
                            insert = Some(format!("/{h} "));
                        }
                    }
                });
        }
    }
    let focused = ui.memory(|m| m.has_focus(id));
    let enter = focused && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
    ui.horizontal_top(|ui| {
        let w = (ui.available_width() - 120.0).max(120.0);
        ui.add(
            egui::TextEdit::multiline(text)
                .id(id)
                .desired_rows(3)
                .desired_width(w)
                .font(egui::TextStyle::Body)
                .hint_text(v.dim(
                    "Votre message (Entrée envoie, Maj+Entrée : nouvelle ligne, / : commandes)",
                )),
        );
        ui.vertical(|ui| {
            let can_send = !text.trim().is_empty();
            if ui
                .add_enabled(
                    can_send,
                    egui::Button::new(v.txt(format!("{} Envoyer", ph::PAPER_PLANE_RIGHT))),
                )
                .clicked()
            {
                act = Some(Act::Send(std::mem::take(text)));
            }
            if busy && ui.button(v.txt(format!("{} Stop", ph::STOP))).clicked() {
                act = Some(Act::Interrupt);
            }
            if !caps.mcp.is_empty() || !caps.agents.is_empty() {
                ui.menu_button(v.txt(format!("{} MCP", ph::PLUG)), |ui| {
                    for (name, st) in &caps.mcp {
                        let col = if st.is_empty() || st == "connected" {
                            v.green
                        } else {
                            v.warn
                        };
                        let label = if st.is_empty() {
                            name.clone()
                        } else {
                            format!("{name} · {st}")
                        };
                        if ui.button(v.txt(label).color(col)).clicked() {
                            insert = Some(format!("/{name} "));
                            ui.close_menu();
                        }
                    }
                });
            }
        });
    });
    if enter && !text.trim().is_empty() {
        act = Some(Act::Send(std::mem::take(text)));
    }
    if let Some(i) = insert {
        *text = i;
        ui.memory_mut(|m| m.request_focus(id));
    }
    act
}
