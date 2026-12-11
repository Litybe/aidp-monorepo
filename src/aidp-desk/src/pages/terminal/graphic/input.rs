//! Input bar: multiline box, send / stop, `/` picker (slash commands + skills) and MCP list.
use super::model::{Caps, SlashItem};
use super::style::View;
use crate::theme::conv;
use egui::{Color32, Id, Key, Modifiers, RichText, Ui};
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
    let items = merged(caps);
    let dismissed_id = id.with("dismissed");
    let active_id = id.with("active");
    let tok = slash_token(text).map(|(start, f)| (start, f.to_string()));
    let hits = match &tok {
        Some((_, f))
            if ui.data(|d| d.get_temp::<String>(dismissed_id)).as_deref() != Some(text) =>
        {
            filter(&items, f)
        }
        _ => Vec::new(),
    };
    let focused = ui.memory(|m| m.has_focus(id));
    let mut active = ui.data(|d| d.get_temp::<usize>(active_id)).unwrap_or(0);
    active = active.min(hits.len().saturating_sub(1));
    let mut pick = None;
    if focused && !hits.is_empty() {
        let (down, up, tab, enter, esc) = ui.input_mut(|i| {
            let mut k = |key| i.consume_key(Modifiers::NONE, key);
            (
                k(Key::ArrowDown),
                k(Key::ArrowUp),
                k(Key::Tab),
                k(Key::Enter),
                k(Key::Escape),
            )
        });
        if down {
            active = (active + 1) % hits.len();
        }
        if up {
            active = (active + hits.len() - 1) % hits.len();
        }
        if tab || enter {
            pick = Some(active);
        }
        if esc {
            ui.data_mut(|d| d.insert_temp(dismissed_id, text.clone()));
        }
    }
    if !hits.is_empty() {
        egui::Frame::new()
            .fill(conv::RAISED)
            .stroke(egui::Stroke::new(1.0, conv::LINE_STRONG))
            .corner_radius(conv::R_MD)
            .inner_margin(4)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                for (i, h) in hits.iter().enumerate() {
                    let desc = h.description.as_deref().filter(|d| !d.is_empty());
                    let label = format!(
                        "/{}  [{}]{}",
                        h.name,
                        badge(&h.kind),
                        desc.map(|d| format!("  {}", truncate(d, 60)))
                            .unwrap_or_default()
                    );
                    if ui.selectable_label(i == active, v.txt(label)).clicked() {
                        pick = Some(i);
                    }
                }
            });
    }
    ui.data_mut(|d| d.insert_temp(active_id, active));
    if let (Some(i), Some((start, _))) = (pick, &tok) {
        insert = Some(apply_item(text, *start, &hits[i].name));
    }
    let enter = focused && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
    let border = if focused { conv::ACCENT } else { conv::LINE };
    egui::Frame::new()
        .fill(conv::PANEL)
        .stroke(egui::Stroke::new(1.0, border))
        .corner_radius(conv::R_MD)
        .inner_margin(egui::Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.add(
                egui::TextEdit::multiline(text)
                    .id(id)
                    .frame(false)
                    .desired_rows(2)
                    .desired_width(f32::INFINITY)
                    .font(egui::TextStyle::Body)
                    .hint_text(v.dim("Écrire un message, / pour les commandes")),
            );
            ui.horizontal(|ui| {
                if !caps.mcp.is_empty() || !caps.agents.is_empty() {
                    ui.menu_button(
                        v.ico(&format!("{} MCP", ph::PLUG), Color32::PLACEHOLDER),
                        |ui| {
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
                        },
                    );
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if busy
                        && ui
                            .add(egui::Button::new(
                                v.ico(&format!("{} Stop", ph::STOP), Color32::PLACEHOLDER),
                            ))
                            .on_hover_text("Interrompre le travail en cours")
                            .clicked()
                    {
                        act = Some(Act::Interrupt);
                    }
                    let send = egui::Button::new(
                        RichText::new(ph::ARROW_UP)
                            .font(crate::theme::icon(16.0))
                            .color(conv::ON_ACCENT),
                    )
                    .fill(conv::ACCENT)
                    .stroke(egui::Stroke::NONE);
                    if ui
                        .add_enabled(!text.trim().is_empty(), send)
                        .on_hover_text("Envoyer")
                        .clicked()
                    {
                        act = Some(Act::Send(std::mem::take(text)));
                    }
                });
            });
        });
    if enter && !text.trim().is_empty() {
        act = Some(Act::Send(std::mem::take(text)));
    }
    if let Some(i) = insert {
        let end = i.chars().count();
        *text = i;
        ui.memory_mut(|m| m.request_focus(id));
        let mut st = egui::TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
        st.cursor.set_char_range(Some(egui::text::CCursorRange::one(
            egui::text::CCursor::new(end),
        )));
        st.store(ui.ctx(), id);
    }
    act
}

/// `slash_items` + `caps.commands` (`command`) + `caps.mcp` (`mcp`), deduped by `(kind, name)`.
fn merged(caps: &Caps) -> Vec<SlashItem> {
    let item = |name: &str, kind: &str, d: Option<&str>| SlashItem {
        name: name.into(),
        kind: kind.into(),
        description: d.filter(|d| !d.is_empty()).map(Into::into),
    };
    let mut all = caps.slash_items.clone();
    all.extend(caps.commands.iter().map(|c| item(c, "command", None)));
    all.extend(caps.mcp.iter().map(|(n, st)| item(n, "mcp", Some(st))));
    let mut seen = std::collections::HashSet::new();
    all.retain(|i| seen.insert((i.kind.clone(), i.name.clone())));
    all
}

fn badge(kind: &str) -> &str {
    match kind {
        "command" => "cmd",
        k => k,
    }
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    s.chars().take(max).collect::<String>() + "…"
}

/// The trailing `/filter` token: at text start or after whitespace, no whitespace after the `/`.
/// Returns its byte offset and the filter.
fn slash_token(text: &str) -> Option<(usize, &str)> {
    let start = text.rfind(char::is_whitespace).map_or(0, |i| {
        i + text[i..].chars().next().map_or(1, char::len_utf8)
    });
    text[start..].strip_prefix('/').map(|f| (start, f))
}

/// Case-insensitive on name and description; prefix matches on the name first, then the rest.
fn filter<'a>(items: &'a [SlashItem], f: &str) -> Vec<&'a SlashItem> {
    let f = f.to_lowercase();
    let (mut pre, mut rest) = (Vec::new(), Vec::new());
    for i in items {
        let n = i.name.to_lowercase();
        if n.starts_with(&f) {
            pre.push(i);
        } else if n.contains(&f)
            || i.description
                .as_deref()
                .is_some_and(|d| d.to_lowercase().contains(&f))
        {
            rest.push(i);
        }
    }
    pre.extend(rest);
    pre.truncate(PICKER_MAX);
    pre
}

/// Replaces the `/filter` token at `start` by `/name `.
fn apply_item(text: &str, start: usize, name: &str) -> String {
    format!("{}/{name} ", &text[..start])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn it(n: &str, k: &str, d: Option<&str>) -> SlashItem {
        SlashItem {
            name: n.into(),
            kind: k.into(),
            description: d.map(Into::into),
        }
    }

    #[test]
    fn token_detection() {
        assert_eq!(slash_token("/he"), Some((0, "he")));
        assert_eq!(
            slash_token(
                "hi
/x"
            ),
            Some((3, "x"))
        );
        assert_eq!(slash_token("a /"), Some((2, "")));
        assert_eq!(slash_token("a/b"), None);
        assert_eq!(slash_token("/he llo"), None);
    }

    #[test]
    fn filter_orders_and_caps() {
        let v = vec![
            it("xhelp", "command", None),
            it("help", "command", None),
            it("zz", "skill", Some("Does HELPful things")),
            it("none", "mcp", None),
        ];
        let n: Vec<_> = filter(&v, "HeLp").iter().map(|i| i.name.as_str()).collect();
        assert_eq!(n, ["help", "xhelp", "zz"]);
        let many: Vec<_> = (0..20)
            .map(|i| it(&format!("c{i}"), "command", None))
            .collect();
        assert_eq!(filter(&many, "").len(), PICKER_MAX);
    }

    #[test]
    fn insert_and_merge() {
        assert_eq!(apply_item("see /he", 4, "help"), "see /help ");
        assert_eq!(apply_item("/r", 0, "rag"), "/rag ");
        let caps = Caps {
            commands: vec!["help".into()],
            mcp: vec![("rag".into(), "connected".into())],
            slash_items: vec![it("help", "command", Some("d")), it("help", "skill", None)],
            ..Caps::default()
        };
        let m = merged(&caps);
        assert_eq!(m.len(), 3);
        assert_eq!(m[0].description.as_deref(), Some("d"));
    }
}
