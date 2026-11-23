//! Page « Mémoire »: port of `pages/memory/**`. Filters, virtual list, detail editor, life-cycle
//! actions, RAG search + reindex, embedding model card (live through the SSE `memory.model`).
mod model;

use crate::actions::ActionState;
use crate::api::keys;
use crate::api::types::List;
use crate::cx::Cx;
use crate::ui::{self, Tone};
use crate::{format, theme};
use egui::{text::LayoutJob, vec2, Color32, RichText, Sense, TextFormat, Ui};
use model::{parse_model, ModelState, MODEL_EVENT};
use serde::Deserialize;
use serde_json::{json, Value};

pub const KINDS: [&str; 6] = [
    "decision",
    "convention",
    "lesson",
    "gotcha",
    "preference",
    "fact",
];
pub const STATUSES: [&str; 5] = ["proposed", "active", "stale", "archived", "superseded"];
const SOURCES: [&str; 8] = [
    "",
    "bible",
    "doc",
    "code",
    "run",
    "ticket",
    "knowledge",
    "memory",
];
const ROW_H: f32 = 44.0;
const LIST_H: f32 = 448.0;
const LIST_H_MIN: f32 = 220.0;
const STACKED_LIST_H: f32 = 240.0;

/// List height from the visible viewport: leaves room for the header and filters.
fn list_height(viewport_h: f32, stacked: bool) -> f32 {
    let h = (viewport_h - 200.0).clamp(LIST_H_MIN, LIST_H.max(viewport_h));
    if stacked {
        // Leave the detail visible under the list.
        h.min(STACKED_LIST_H)
    } else {
        h
    }
}
const TEXT_MAX: usize = 600;

pub fn kind_label(k: &str) -> &str {
    match k {
        "decision" => "décision",
        "convention" => "convention",
        "lesson" => "leçon",
        "gotcha" => "piège",
        "preference" => "préférence",
        "fact" => "fait",
        o => o,
    }
}

pub fn status_label(s: &str) -> &str {
    match s {
        "proposed" => "proposée",
        "active" => "active",
        "stale" => "périmée",
        "archived" => "archivée",
        "superseded" => "remplacée",
        o => o,
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Scope {
    pub route: Option<String>,
    pub paths: Vec<String>,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct MemRef {
    #[serde(rename = "type")]
    pub kind: String,
    pub id: String,
}

/// One memory of `GET /api/memory` (C10).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Memory {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub text: String,
    pub scope: Scope,
    pub refs: Vec<MemRef>,
    pub confidence: Option<f64>,
    pub evidence: Option<f64>,
    pub status: String,
    pub supersedes: Option<String>,
    pub last_used_at: Option<String>,
    pub uses: Option<u64>,
}

/// One result of `GET /api/rag/search`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct RagHit {
    pub id: String,
    pub source: String,
    pub path: String,
    /// `[start, end]`, or a string like `12-30`.
    pub lines: Value,
    pub score: f64,
    pub text: String,
}

/// Body of `GET /api/rag/search`: the hits sit under `hits`.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct RagSearch {
    pub hits: Vec<RagHit>,
}

/// `path:L12-30`, from `lines` as `[12, 30]` or `"12-30"`; the bare path when there is none.
pub fn citation(path: &str, lines: &Value) -> String {
    match lines {
        Value::Array(a) if a.len() >= 2 => format!("{path}:L{}-{}", a[0], a[1]),
        Value::String(s) if !s.is_empty() => format!("{path}:L{}", s.trim_start_matches('L')),
        _ => path.to_string(),
    }
}

/// Percent-encoding of a query value.
pub fn enc(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// `?a=1&b=x` without the empty values; empty when none is left.
pub fn query_string(params: &[(&str, &str)]) -> String {
    let parts: Vec<String> = params
        .iter()
        .filter(|(_, v)| !v.is_empty())
        .map(|(k, v)| format!("{k}={}", enc(v)))
        .collect();
    if parts.is_empty() {
        String::new()
    } else {
        format!("?{}", parts.join("&"))
    }
}

#[derive(Default)]
struct Edit {
    title: String,
    text: String,
    kind: String,
}

#[derive(Default)]
pub struct MemoryPage {
    status: String,
    kind: String,
    draft: String,
    q: String,
    selected: Option<String>,
    edit: Option<Edit>,
    into: String,
    // RAG search.
    search_draft: String,
    source: String,
    submitted: String,
    reindex: Option<String>,
    model: ModelState,
}

impl MemoryPage {
    pub fn ui(&mut self, ui: &mut Ui, cx: &mut Cx) {
        self.follow_events(cx);
        if ui.available_width() < theme::BP_NARROW {
            ui::page_title(ui, "Mémoire");
            ui.horizontal_wrapped(|ui| self.reindex_button(ui, cx));
        } else {
            ui.horizontal(|ui| {
                ui::page_title(ui, "Mémoire");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    self.reindex_button(ui, cx);
                });
            });
        }
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui::muted(
                    ui,
                    "Faits, préférences et propositions apprises par les runs.",
                );
                ui.add_space(theme::GAP);
                model::card(ui, cx, &mut self.model);
                ui.add_space(theme::GAP);
                self.filters(ui);
                ui.add_space(theme::GAP);
                self.manager(ui, cx);
                ui.add_space(theme::GAP);
                self.search(ui, cx);
            });
    }

    /// Applies the newest `memory.model` event of the stream (bounded ring, nothing polled).
    fn follow_events(&mut self, cx: &mut Cx) {
        let newest = cx
            .realtime
            .recent
            .iter()
            .rfind(|e| e.kind == MODEL_EVENT && e.id > self.model.seen)
            .map(|e| (e.id, parse_model(&e.data)));
        if let Some((id, m)) = newest {
            self.model.seen = id;
            if m.is_some() {
                self.model.live = m;
            }
        }
    }

    fn reindex_button(&mut self, ui: &mut Ui, cx: &mut Cx) {
        const ID: &str = "rag:reindex";
        if let Some(r) = cx.actions.take_result(ID) {
            let n = |k: &str| r.get(k).and_then(Value::as_u64).unwrap_or(0);
            self.reindex = Some(format!(
                "{} indexés, {} mis à jour, {} retirés",
                n("indexed"),
                n("updated"),
                n("removed")
            ));
        }
        match cx.action_state(ID) {
            ActionState::Pending => {
                ui::muted(ui, "indexation…");
            }
            ActionState::Failed(e) => {
                ui.colored_label(theme::get().failure, e.to_string());
            }
            _ => {
                if let Some(r) = &self.reindex {
                    ui.colored_label(theme::get().success, r);
                }
            }
        }
        let body = cx.project.as_ref().map(|p| json!({ "project": p }));
        if cx.action_button(ui, ID, "Réindexer", "/rag/reindex", body, None) {
            self.reindex = None;
        }
    }

    fn filters(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            let status = &mut self.status;
            egui::ComboBox::from_id_salt("mem-status")
                .selected_text(if status.is_empty() {
                    "tous les statuts"
                } else {
                    status_label(status)
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(status, String::new(), "tous les statuts");
                    for s in STATUSES {
                        ui.selectable_value(status, s.to_string(), status_label(s));
                    }
                });
            let kind = &mut self.kind;
            egui::ComboBox::from_id_salt("mem-kind")
                .selected_text(if kind.is_empty() {
                    "tous les types"
                } else {
                    kind_label(kind)
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(kind, String::new(), "tous les types");
                    for k in KINDS {
                        ui.selectable_value(kind, k.to_string(), kind_label(k));
                    }
                });
            let r = ui::search_field(ui, &mut self.draft, "texte, titre, tag", 180.0);
            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if ui.button("Filtrer").clicked() || enter {
                self.q = self.draft.trim().to_string();
            }
        });
    }

    fn manager(&mut self, ui: &mut Ui, cx: &mut Cx) {
        let Some(p) = cx.scope() else {
            cx.pick_project(ui);
            return;
        };
        let qs = query_string(&[
            ("project", &p),
            ("status", &self.status),
            ("kind", &self.kind),
            ("q", &self.q),
        ]);
        let key = format!(
            "{}/list/{p}/{}/{}/{}",
            keys::MEMORY,
            self.status,
            self.kind,
            self.q
        );
        let q = cx.get::<List<Memory>>(&key, &format!("/memory{qs}"));
        let retry = ui::query_ui(ui, &q, |ui, memories| {
            let items = &memories.0;
            let sel = self
                .selected
                .as_ref()
                .and_then(|id| items.iter().find(|m| &m.id == id));
            let sel_id = sel.map(|m| m.id.clone());
            if ui.available_width() < theme::BP_STACK {
                self.list(ui, items, true);
                ui.add_space(theme::GAP);
                match sel {
                    Some(m) => self.detail(ui, cx, m),
                    None => ui::muted(ui, "Choisis une mémoire."),
                }
            } else {
                ui.columns(2, |cols| {
                    self.list(&mut cols[0], items, false);
                    match sel {
                        Some(m) => self.detail(&mut cols[1], cx, m),
                        None => ui::muted(&mut cols[1], "Choisis une mémoire."),
                    }
                });
            }
            if sel_id.is_none() {
                self.edit = None;
            }
        });
        if retry {
            cx.store.retry(&key);
        }
    }

    fn list(&mut self, ui: &mut Ui, items: &[Memory], stacked: bool) {
        if items.is_empty() {
            ui::muted(ui, "aucune mémoire pour ce filtre");
            return;
        }
        let t = theme::get();
        let w = ui.available_width();
        let list_h = list_height(ui.clip_rect().height(), stacked);
        let mut picked: Option<String> = None;
        egui::Frame::new()
            .stroke(egui::Stroke::new(1.0, t.line))
            .corner_radius(theme::RADIUS)
            .show(ui, |ui| {
                ui.allocate_ui(vec2(w - 2.0, list_h), |ui| {
                    ui::virtual_list(ui, ROW_H, items.len(), |ui, i| {
                        let m = &items[i];
                        let selected = self.selected.as_deref() == Some(m.id.as_str());
                        let (rect, resp) = ui
                            .allocate_exact_size(vec2(ui.available_width(), ROW_H), Sense::click());
                        if selected || resp.hovered() {
                            ui.painter().rect_filled(rect, 0.0, t.raised);
                        }
                        let pad = vec2(12.0, 4.0);
                        let inner = rect.shrink2(pad);
                        let p = ui.painter().with_clip_rect(rect);
                        let mut tj = LayoutJob::simple_singleline(
                            m.title.clone(),
                            egui::TextStyle::Body.resolve(ui.style()),
                            t.ink,
                        );
                        tj.wrap.max_width = inner.width();
                        tj.wrap.max_rows = 1;
                        tj.wrap.break_anywhere = true;
                        tj.wrap.overflow_character = Some('…');
                        let title = p.layout_job(tj);
                        let elided = title.elided;
                        p.galley(inner.left_top(), title, t.ink);
                        let meta = meta_job(m, inner.width(), ui.style());
                        let g = p.layout_job(meta);
                        p.galley(
                            egui::pos2(inner.left(), inner.bottom() - g.size().y),
                            g,
                            t.ink_muted,
                        );
                        p.line_segment(
                            [rect.left_bottom(), rect.right_bottom()],
                            egui::Stroke::new(1.0, t.line),
                        );
                        let resp = if elided {
                            resp.on_hover_text(&m.title)
                        } else {
                            resp
                        };
                        if resp.clicked() {
                            picked = Some(m.id.clone());
                        }
                    });
                });
            });
        if let Some(id) = picked {
            if self.selected.as_ref() != Some(&id) {
                self.edit = None;
                self.into.clear();
            }
            self.selected = Some(id);
        }
    }

    fn detail(&mut self, ui: &mut Ui, cx: &mut Cx, m: &Memory) {
        let t = theme::get();
        let id = &m.id;
        let aid = |what: &str| format!("mem:{what}:{id}");
        let enc_id = enc(id);
        // Replies of this memory's actions.
        for what in ["approve", "archive", "merge", "edit"] {
            if cx.actions.take_result(&aid(what)).is_some() {
                cx.invalidate(keys::MEMORY);
                match what {
                    "merge" => self.into.clear(),
                    "edit" => self.edit = None,
                    _ => {}
                }
            }
        }
        ui::card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(&m.title).family(crate::theme::bold_family()));
            let mut meta = format!(
                "{} · {} · {}",
                m.id,
                kind_label(&m.kind),
                status_label(&m.status)
            );
            if let Some(u) = m.uses {
                meta += &format!(" · {u} usages");
            }
            if let Some(l) = m.last_used_at.as_deref().filter(|l| !l.is_empty()) {
                meta += &format!(" · dernier {}", format::datetime_iso(Some(l)));
            }
            ui.label(RichText::new(meta).small().color(t.ink_muted));
            ui.add_space(theme::GAP);
            if self.edit.is_some() {
                self.edit_form(ui, cx, m, &enc_id, &aid("edit"));
            } else {
                ui.label(&m.text);
                ui.add_space(4.0);
                egui::Grid::new("mem-meta").num_columns(2).show(ui, |ui| {
                    let mut row = |k: &str, v: String| {
                        if !v.is_empty() {
                            ui.label(RichText::new(k).small().color(t.ink_muted));
                            ui.label(RichText::new(v).small());
                            ui.end_row();
                        }
                    };
                    row("Route", m.scope.route.clone().unwrap_or_default());
                    row("Chemins", m.scope.paths.join(", "));
                    row("Tags", m.scope.tags.join(", "));
                    row(
                        "Références",
                        m.refs
                            .iter()
                            .map(|r| format!("{} {}", r.kind, r.id))
                            .collect::<Vec<_>>()
                            .join(", "),
                    );
                    row("Remplace", m.supersedes.clone().unwrap_or_default());
                });
                ui.add_space(theme::GAP);
                let body = cx.project.as_ref().map(|p| json!({ "project": p }));
                let can_approve = m.status == "proposed" || m.status == "stale";
                let can_archive = m.status != "archived" && m.status != "superseded";
                ui.horizontal_wrapped(|ui| {
                    if can_approve {
                        cx.action_button(
                            ui,
                            &aid("approve"),
                            "Approuver",
                            &format!("/memory/{enc_id}/approve"),
                            body.clone(),
                            None,
                        );
                    }
                    if can_archive {
                        cx.action_button(
                            ui,
                            &aid("archive"),
                            "Archiver",
                            &format!("/memory/{enc_id}/archive"),
                            body,
                            None,
                        );
                    }
                    if ui.button("Éditer").clicked() {
                        self.edit = Some(Edit {
                            title: m.title.clone(),
                            text: m.text.clone(),
                            kind: m.kind.clone(),
                        });
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.into)
                            .desired_width(110.0)
                            .hint_text("M-12"),
                    );
                    let into = self.into.trim().to_string();
                    let busy = cx.action_state(&aid("merge")) == ActionState::Pending;
                    if ui
                        .add_enabled(!busy && !into.is_empty(), egui::Button::new("Fusionner"))
                        .clicked()
                    {
                        cx.post(
                            &aid("merge"),
                            &format!("/memory/{enc_id}/merge"),
                            Some(json!({ "into": into, "project": cx.project })),
                            None,
                        );
                    }
                });
                let err = ["approve", "archive", "merge"].iter().find_map(|w| {
                    match cx.action_state(&aid(w)) {
                        ActionState::Failed(e) => Some(e),
                        _ => None,
                    }
                });
                if let Some(e) = err {
                    ui.colored_label(t.failure, e.to_string());
                }
            }
        });
    }

    fn edit_form(&mut self, ui: &mut Ui, cx: &mut Cx, m: &Memory, enc_id: &str, eid: &str) {
        let Some(e) = self.edit.as_mut() else { return };
        ui.add(egui::TextEdit::singleline(&mut e.title).desired_width(f32::INFINITY));
        egui::ComboBox::from_id_salt("mem-edit-kind")
            .selected_text(kind_label(&e.kind))
            .show_ui(ui, |ui| {
                for k in KINDS {
                    ui.selectable_value(&mut e.kind, k.to_string(), kind_label(k));
                }
            });
        ui.add(
            egui::TextEdit::multiline(&mut e.text)
                .desired_width(f32::INFINITY)
                .desired_rows(5)
                .char_limit(TEXT_MAX),
        );
        let mut done = false;
        ui.horizontal_wrapped(|ui| {
            let busy = cx.action_state(eid) == ActionState::Pending;
            if ui
                .add_enabled(!busy, egui::Button::new("Enregistrer"))
                .clicked()
            {
                let body = json!({ "title": e.title, "text": e.text, "kind": e.kind, "project": cx.project });
                cx.patch(eid, &format!("/memory/{enc_id}"), Some(body), None);
            }
            if ui.button("Annuler").clicked() {
                done = true;
            }
        });
        if let ActionState::Failed(err) = cx.action_state(eid) {
            ui.colored_label(theme::get().failure, err.to_string());
        }
        let _ = m;
        if done {
            self.edit = None;
        }
    }

    fn search(&mut self, ui: &mut Ui, cx: &mut Cx) {
        ui::card(ui, |ui| {
            ui.label(
                RichText::new("Recherche dans le corpus")
                    .family(crate::theme::bold_family())
                    .size(15.0),
            );
            ui.horizontal_wrapped(|ui| {
                let r =
                    ui::search_field(ui, &mut self.search_draft, "vitesse du Rigidbody2D", 280.0);
                let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                let source = &mut self.source;
                egui::ComboBox::from_id_salt("rag-source")
                    .selected_text(if source.is_empty() {
                        "toutes les sources"
                    } else {
                        source.as_str()
                    })
                    .show_ui(ui, |ui| {
                        for s in SOURCES {
                            let l = if s.is_empty() {
                                "toutes les sources"
                            } else {
                                s
                            };
                            ui.selectable_value(source, s.to_string(), l);
                        }
                    });
                if ui.button("Chercher").clicked() || enter {
                    self.submitted = self.search_draft.trim().to_string();
                }
            });
            if self.submitted.is_empty() {
                return;
            }
            let Some(p) = cx.scope() else {
                cx.pick_project(ui);
                return;
            };
            let qs = query_string(&[
                ("project", &p),
                ("q", &self.submitted),
                ("source", &self.source),
            ]);
            let key = format!("rag/{p}/{}/{}", self.submitted, self.source);
            let q = cx.get::<RagSearch>(&key, &format!("/rag/search{qs}"));
            let retry = ui::query_ui(ui, &q, |ui, hits| {
                if hits.hits.is_empty() {
                    ui::muted(ui, "aucun résultat");
                    return;
                }
                let t = theme::get();
                egui::ScrollArea::vertical()
                    .id_salt("rag-hits")
                    .max_height(384.0)
                    .show(ui, |ui| {
                        for h in &hits.hits {
                            ui::card(ui, |ui| {
                                ui.set_width(ui.available_width());
                                let mut job = LayoutJob::default();
                                let mono = egui::FontId::monospace(theme::SIZE_MONO);
                                job.wrap.break_anywhere = true;
                                job.append(
                                    &citation(&h.path, &h.lines),
                                    0.0,
                                    TextFormat::simple(mono.clone(), t.accent),
                                );
                                job.append(
                                    &format!(" · {}", h.source),
                                    0.0,
                                    TextFormat::simple(mono, t.ink_faint),
                                );
                                ui.label(job);
                                let clip: Vec<&str> = h.text.lines().take(4).collect();
                                ui.label(RichText::new(clip.join("\n")).small().color(t.ink_soft));
                            });
                        }
                    });
            });
            if retry {
                cx.store.retry(&key);
            }
        });
    }
}

/// Second line of a list row: id, type, status (amber when proposed), evidence, confidence.
fn meta_job(m: &Memory, width: f32, style: &egui::Style) -> LayoutJob {
    let t = theme::get();
    let font = egui::TextStyle::Small.resolve(style);
    let mut job = LayoutJob::default();
    job.wrap.max_width = width;
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let mut add = |s: String, c: Color32| {
        job.append(&s, 0.0, TextFormat::simple(font.clone(), c));
    };
    add(format!("{}  {}  ", m.id, kind_label(&m.kind)), t.ink_muted);
    add(
        status_label(&m.status).to_string(),
        if m.status == "proposed" {
            t.running
        } else {
            t.ink_muted
        },
    );
    if let Some(e) = m.evidence.filter(|e| *e != 0.0) {
        add(format!("  preuves {e}"), t.ink_muted);
    }
    if let Some(c) = m.confidence {
        add(format!("  conf. {}%", (c * 100.0).round()), t.ink_muted);
    }
    job
}

#[allow(dead_code)]
fn _tone_used(_: Tone) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn citation_formats() {
        assert_eq!(citation("Docs/a.md", &json!([12, 30])), "Docs/a.md:L12-30");
        assert_eq!(citation("Docs/a.md", &json!("5-9")), "Docs/a.md:L5-9");
        assert_eq!(citation("Docs/a.md", &json!("L5-9")), "Docs/a.md:L5-9");
        assert_eq!(citation("Docs/a.md", &Value::Null), "Docs/a.md");
    }

    #[test]
    fn query_strings() {
        assert_eq!(query_string(&[("status", ""), ("q", "")]), "");
        assert_eq!(query_string(&[("status", "stale")]), "?status=stale");
        assert_eq!(
            query_string(&[("q", "a b&é"), ("source", "bible")]),
            "?q=a%20b%26%C3%A9&source=bible"
        );
    }

    #[test]
    fn memory_and_hit_parse() {
        let l: List<Memory> = serde_json::from_value(json!([{
            "id":"M-1","kind":"lesson","title":"T","text":"x","status":"proposed",
            "scope":{"route":"code","tags":["physics"]},"refs":[{"type":"issue","id":"GH-214"}],
            "confidence":0.8,"evidence":1,"uses":3
        }]))
        .unwrap();
        let m = &l.0[0];
        assert_eq!(
            (m.refs[0].kind.as_str(), m.uses, m.scope.tags.len()),
            ("issue", Some(3), 1)
        );
        let h: RagHit = serde_json::from_value(
            json!({"id":"c1","source":"bible","path":"p.md","lines":[10,24],"score":3.2,"text":"t"}),
        )
        .unwrap();
        assert_eq!(citation(&h.path, &h.lines), "p.md:L10-24");
    }

    #[test]
    fn rag_search_route_shape() {
        let r: RagSearch = serde_json::from_value(json!({
            "project":"p","query":"q","usedTokens":5,"budgetTokens":100,"dropped":0,
            "hits":[{"id":"c1","source":"bible","path":"p.md","lines":"L12-L30",
                     "citation":"p.md:L12-L30","title":"T","score":1.5,"via":"bm25","text":"t"}]
        }))
        .unwrap();
        assert_eq!((r.hits.len(), r.hits[0].id.as_str()), (1, "c1"));
    }

    #[test]
    fn list_height_bounds() {
        assert_eq!(list_height(300.0, false), LIST_H_MIN);
        assert_eq!(list_height(700.0, false), 500.0);
        assert_eq!(list_height(1400.0, false), 1200.0);
        assert_eq!(list_height(1400.0, true), STACKED_LIST_H);
        assert_eq!(list_height(300.0, true), LIST_H_MIN);
    }

    #[test]
    fn labels() {
        assert_eq!(kind_label("lesson"), "leçon");
        assert_eq!(status_label("stale"), "périmée");
        assert_eq!(status_label("x"), "x");
    }
}
