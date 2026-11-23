use super::diff_logic::*;
use crate::actions::ActionState;
use crate::api::types::pr::{PrDetail, PrThread};
use crate::cx::Cx;
use crate::theme;
use crate::ui::{self, Tone};
use egui::{pos2, vec2, Align2, Color32, FontId, Rect, RichText, Sense, Ui, Vec2};
use serde_json::Value;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::sync::Arc;
use std::time::{Duration, Instant};

const PAD_X: f32 = 8.0;
const EDITOR_H: f32 = 132.0;
const HEADER_H: f32 = 24.0;
const POLL: Duration = Duration::from_secs(2);
const BAR_H: f32 = 96.0;
const PREF_PREFIX: &str = "pr-annotations:";

struct Parsed {
    hash: u64,
    rows: Vec<Row>,
    idx: HashMap<(Side, u32), usize>,
}

struct Editor {
    path: String,
    side: Side,
    start: u32,
    end: u32,
    line_text: String,
    text: String,
    edit: Option<u64>,
    focused: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Fix,
    Publish,
}

struct Batch {
    mode: Mode,
    ids: Vec<u64>,
    posted: HashMap<u64, u64>,
    note: String,
    fix_sent: bool,
    last_poll: Instant,
}

#[derive(Default)]
pub struct ReviewState {
    key: String,
    pub anns: Vec<Annotation>,
    dirty: bool,
    editor: Option<Editor>,
    drag: Option<(String, (Side, u32))>,
    drag_end: Option<(Side, u32)>,
    last: Option<(String, (Side, u32))>,
    hover: Option<(String, (Side, u32))>,
    expanded: HashMap<String, HashSet<usize>>,
    parsed: HashMap<String, Parsed>,
    note: String,
    batch: Option<Batch>,
    pub can_fix: bool,
    /// Diff text size (0 = not loaded from the prefs yet); Ctrl+wheel over a diff changes it.
    pub size: f32,
    pub detail: Option<Arc<PrDetail>>,
    stale: HashSet<u64>,
    eff: HashMap<u64, (u32, u32)>,
    session: Option<String>,
    error: Option<String>,
    seed: bool,
}

enum Slot {
    Row(usize),
    Fold(usize, usize),
    Gap(u32),
    Thread,
    Ann(usize),
    Editor,
}

type SlotEntry = (Slot, f32, Option<Arc<egui::Galley>>);

enum Act {
    Save,
    Cancel,
    Delete(u64),
    Edit(u64),
    Expand(usize),
}

impl ReviewState {
    pub fn bind(&mut self, cx: &mut Cx, repo: &str, number: u64) {
        let key = format!("{PREF_PREFIX}{repo}#{number}");
        if self.key == key {
            return;
        }
        self.key = key.clone();
        self.seed = std::env::var_os("AIDP_DESK_SHOTS_ANNOTATE").is_some();
        self.anns = cx
            .prefs()
            .get(&key)
            .and_then(|s| serde_json::from_str(s).ok())
            .unwrap_or_default();
        self.editor = None;
        self.batch = None;
        self.session = None;
    }

    pub fn flush(&mut self, cx: &mut Cx) {
        if self.dirty && !self.seed {
            if let Ok(s) = serde_json::to_string(&self.anns) {
                cx.prefs().set(&self.key, &s);
            }
        }
        self.dirty = false;
    }

    fn next_id(&self) -> u64 {
        self.anns.iter().map(|a| a.id).max().unwrap_or(0) + 1
    }

    fn open_editor(&mut self, path: &str, s: Span, line_text: String, edit: Option<&Annotation>) {
        self.editor = Some(Editor {
            path: path.into(),
            side: s.side,
            start: s.start,
            end: s.end,
            line_text,
            text: edit.map(|a| a.text.clone()).unwrap_or_default(),
            edit: edit.map(|a| a.id),
            focused: false,
        });
    }

    fn ensure_parsed(&mut self, name: &str, patch: &str) {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        patch.hash(&mut h);
        let hash = h.finish();
        if self.parsed.get(name).is_some_and(|p| p.hash == hash) {
            return;
        }
        let rows = parse(patch);
        let idx = index(&rows);
        self.parsed.insert(name.into(), Parsed { hash, rows, idx });
    }
}

fn thread_text(th: &PrThread) -> String {
    let head = match (th.is_resolved, th.is_outdated) {
        (true, _) => "GitHub · résolu",
        (_, true) => "GitHub · obsolète",
        _ => "GitHub",
    };
    let body = th
        .comments
        .iter()
        .map(|c| format!("{} : {}", c.author, c.body.trim()))
        .collect::<Vec<_>>()
        .join("\n");
    format!("{head}\n{body}")
}

fn status_word(s: Status) -> (&'static str, Tone) {
    match s {
        Status::Draft => ("brouillon", Tone::Warn),
        Status::Published => ("publiée", Tone::Ok),
        Status::Sent => ("envoyée", Tone::Ok),
    }
}

fn row_colors(kind: RowKind) -> (Color32, Color32) {
    let t = theme::get();
    match kind {
        RowKind::Add => (t.success.gamma_multiply(0.2), t.ink),
        RowKind::Del => (t.failure.gamma_multiply(0.2), t.ink),
        RowKind::Hunk => (t.raised, t.accent),
        RowKind::Ctx => (Color32::TRANSPARENT, t.ink_soft),
        RowKind::Note => (Color32::TRANSPARENT, t.ink_faint),
    }
}

fn in_span(a: (Side, u32), s: Option<(Side, u32, u32)>) -> bool {
    s.is_some_and(|(side, lo, hi)| a.0 == side && (lo..=hi).contains(&a.1))
}

pub fn show(ui: &mut Ui, rs: &mut ReviewState, name: &str, patch: &str, threads: &[PrThread]) {
    let t = theme::get();
    rs.ensure_parsed(name, patch);
    let Some(parsed) = rs.parsed.remove(name) else {
        return;
    };
    let rows = &parsed.rows;
    let idx = &parsed.idx;

    if rs.seed && rs.anns.is_empty() {
        if let Some(i) = rows.iter().position(|r| r.kind == RowKind::Add) {
            let (side, start) = anchor(&rows[i]).unwrap_or((Side::Right, 1));
            let end_row = rows
                .get(i + 1)
                .filter(|r| r.kind == RowKind::Add)
                .unwrap_or(&rows[i]);
            let end = anchor(end_row).map_or(start, |a| a.1);
            rs.anns.push(Annotation {
                id: 1,
                path: name.into(),
                side,
                start,
                end,
                text: "Extraire ce bloc dans une fonction nommée, et couvrir le cas limite par un test."
                    .into(),
                line_text: end_row.text.clone(),
                status: Status::Draft,
                comment_id: None,
            });
        }
    }

    let mut at_row: HashMap<usize, Vec<usize>> = HashMap::new();
    let mut stale_list = Vec::new();
    for (ai, a) in rs.anns.iter().enumerate().filter(|(_, a)| a.path == name) {
        if a.status == Status::Draft {
            match effective(a, &reanchor(a, rows, idx)) {
                Some((s, e)) => {
                    rs.eff.insert(a.id, (s, e));
                    rs.stale.remove(&a.id);
                    if let Some(r) = idx.get(&(a.side, e)) {
                        at_row.entry(*r).or_default().push(ai);
                    }
                }
                None => {
                    rs.stale.insert(a.id);
                    stale_list.push(ai);
                }
            }
        } else if let Some(r) = idx.get(&(a.side, a.end)) {
            at_row.entry(*r).or_default().push(ai);
        }
    }
    let mut thread_at: HashMap<usize, Vec<usize>> = HashMap::new();
    for (ti, th) in threads.iter().enumerate() {
        if th.path.as_deref() != Some(name) {
            continue;
        }
        if let Some(r) = th.line.and_then(|l| idx.get(&(Side::Right, l as u32))) {
            thread_at.entry(*r).or_default().push(ti);
        }
    }
    let editor_row = rs
        .editor
        .as_ref()
        .filter(|e| e.path == name)
        .and_then(|e| idx.get(&(e.side, e.end)).copied());
    let pinned: BTreeSet<usize> = at_row
        .keys()
        .chain(thread_at.keys())
        .chain(editor_row.iter())
        .copied()
        .collect();

    let width = ui.available_width();
    rs.size = clamp_diff_size(rs.size);
    let (plus_w, num_w) = gutter_geom(rs.size);
    let gutter = plus_w + 2.0 * num_w;
    let text_w = (width - gutter - 3.0 * PAD_X).max(120.0);
    let mono = FontId::monospace(rs.size);
    let small = FontId::proportional(theme::SIZE_SMALL);
    let row_h = ui.fonts(|f| f.row_height(&mono)) + 3.0;
    let char_w = ui.fonts(|f| f.glyph_width(&mono, 'M'));
    // Longest-line scan is O(patch): one cached entry per file, keyed by patch hash and font size.
    let longest_id = egui::Id::new(("diff-longest", name));
    let key = (parsed.hash, rs.size.to_bits());
    let longest = match ui.data(|d| d.get_temp::<((u64, u32), usize)>(longest_id)) {
        Some((k, n)) if k == key => n,
        _ => {
            let n = rows
                .iter()
                .map(|r| r.text.chars().count() + 3 * r.text.matches('\t').count())
                .max()
                .unwrap_or(0);
            ui.data_mut(|d| d.insert_temp(longest_id, (key, n)));
            n
        }
    };
    let content_w = width.max(gutter + 3.0 * PAD_X + (longest + 2) as f32 * char_w);
    let lay = |ui: &Ui, text: String, color: Color32| {
        ui.painter().layout(text, small.clone(), color, text_w)
    };

    let expanded = rs.expanded.entry(name.into()).or_default().clone();
    let mut slots: Vec<SlotEntry> = Vec::new();
    let push_ann = |slots: &mut Vec<SlotEntry>, ai: usize, ui: &Ui, rs: &ReviewState| {
        let a = &rs.anns[ai];
        let compact = shadowed(a, threads);
        let galley = (!compact).then(|| lay(ui, a.text.clone(), t.ink));
        let h = HEADER_H + galley.as_ref().map_or(0.0, |g| g.size().y + 8.0);
        slots.push((Slot::Ann(ai), h, galley));
    };
    for ai in &stale_list {
        push_ann(&mut slots, *ai, ui, rs);
    }
    for item in view(rows, &expanded, &pinned) {
        match item {
            Item::Row(i) => {
                slots.push((Slot::Row(i), row_h, None));
                for ti in thread_at.get(&i).into_iter().flatten() {
                    let g = lay(ui, thread_text(&threads[*ti]), t.ink_soft);
                    slots.push((Slot::Thread, g.size().y + 14.0, Some(g)));
                }
                for ai in at_row.get(&i).into_iter().flatten() {
                    push_ann(&mut slots, *ai, ui, rs);
                }
                if editor_row == Some(i) {
                    slots.push((Slot::Editor, EDITOR_H, None));
                }
            }
            Item::Fold(a, b) => slots.push((Slot::Fold(a, b), row_h, None)),
            Item::Gap(n) => slots.push((Slot::Gap(n), row_h, None)),
        }
    }
    let mut ys = Vec::with_capacity(slots.len());
    let mut total = 0.0;
    for (_, h, _) in &slots {
        ys.push(total);
        total += h;
    }

    let live_span = match (&rs.drag, rs.drag_end, &rs.editor) {
        (Some((p, a)), Some(b), _) if p == name => {
            let s = span(*a, b);
            Some((s.side, s.start, s.end))
        }
        (_, _, Some(e)) if e.path == name => Some((e.side, e.start, e.end)),
        _ => None,
    };
    let pointer = ui.input(|i| i.pointer.hover_pos());
    let pressed = ui.input(|i| i.pointer.primary_pressed());
    let shift = ui.input(|i| i.modifiers.shift);
    let mut acts: Vec<Act> = Vec::new();
    let mut editor = rs.editor.take();
    let mut hover_now: Option<(Side, u32)> = None;
    let mut press_at: Option<(Side, u32)> = None;

    egui::ScrollArea::horizontal()
        .id_salt(("diff-x", name))
        .auto_shrink([false, true])
        .show_viewport(ui, |ui, viewport| {
            {
                // Natural height inside the page scroll: paint only the rows in the visible rect.
                // `Sense::drag` claims the drag so selecting a line range never drag-scrolls the page.
                let (area, _) = ui.allocate_exact_size(vec2(content_w, total), Sense::drag());
                let vp = ui.clip_rect().translate(-area.min.to_vec2());
                // Boxes follow the horizontal scroll so they stay in the visible viewport.
                let pin = viewport.min.x.max(0.0);
                if ui.rect_contains_pointer(area) && ui.input(|i| i.modifiers.command) {
                    // egui 0.31 reports Ctrl+wheel once in `raw_scroll_delta` (page scroll uses the smooth delta,
                    // which excludes it) but spreads `zoom_delta` over several frames: use the raw one only, then
                    // consume it so one notch is one step.
                    let wheel = ui.input_mut(|i| {
                        let y = i.raw_scroll_delta.y;
                        i.raw_scroll_delta = Vec2::ZERO;
                        i.smooth_scroll_delta = Vec2::ZERO;
                        y
                    });
                    if wheel != 0.0 {
                        rs.size = step_diff_size(rs.size, wheel.signum());
                    }
                }
                {
                    let first = ys.partition_point(|y| *y <= vp.min.y).saturating_sub(1);
                    let painter = ui.painter().clone();
                    for (k, (slot, h, galley)) in slots.iter().enumerate().skip(first) {
                        if ys[k] > vp.max.y {
                            break;
                        }
                        let r = Rect::from_min_size(
                            pos2(area.left(), area.top() + ys[k]),
                            vec2(content_w, *h),
                        );
                        let body_x = r.left() + gutter + PAD_X;
                        match slot {
                            Slot::Row(i) => {
                                let row = &rows[*i];
                                let (fill, ink) = row_colors(row.kind);
                                let a = anchor(row);
                                let hot = pointer.is_some_and(|p| r.contains(p) && vp_hit(ui, p));
                                painter.rect_filled(r, 0.0, fill);
                                if a.is_some_and(|a| in_span(a, live_span)) {
                                    painter.rect_filled(r, 0.0, t.selected);
                                }
                                if row.kind == RowKind::Hunk {
                                    painter.text(
                                        pos2(r.left() + PAD_X, r.center().y),
                                        Align2::LEFT_CENTER,
                                        &row.text,
                                        mono.clone(),
                                        ink,
                                    );
                                    continue;
                                }
                                if row.kind == RowKind::Note {
                                    painter.text(
                                        pos2(body_x, r.center().y),
                                        Align2::LEFT_CENTER,
                                        &row.text,
                                        mono.clone(),
                                        ink,
                                    );
                                    continue;
                                }
                                let sign = match row.kind {
                                    RowKind::Add => "+",
                                    RowKind::Del => "-",
                                    _ => " ",
                                };
                                let text = format!("{sign} {}", row.text.replace('\t', "    "));
                                painter
                                    .with_clip_rect(r.intersect(painter.clip_rect()))
                                    .text(
                                        pos2(body_x, r.center().y),
                                        Align2::LEFT_CENTER,
                                        text,
                                        mono.clone(),
                                        ink,
                                    );
                                // Gutter pinned to the visible left, drawn after the code so it covers it.
                                let gx = r.left() + pin;
                                let g_r = Rect::from_min_size(
                                    pos2(gx, r.top()),
                                    vec2(gutter, r.height()),
                                );
                                painter.rect_filled(g_r, 0.0, t.card);
                                painter.rect_filled(g_r, 0.0, fill);
                                if a.is_some_and(|a| in_span(a, live_span)) {
                                    painter.rect_filled(g_r, 0.0, t.selected);
                                }
                                for (n, x) in [(row.old, plus_w), (row.new, plus_w + num_w)] {
                                    if let Some(n) = n {
                                        painter.text(
                                            pos2(gx + x + num_w - 6.0, r.center().y),
                                            Align2::RIGHT_CENTER,
                                            n.to_string(),
                                            mono.clone(),
                                            t.ink_faint,
                                        );
                                    }
                                }
                                if let (Some(a), true) = (a, hot) {
                                    hover_now = Some(a);
                                    let plus = Rect::from_min_size(
                                        pos2(gx + 2.0, r.top() + 1.0),
                                        vec2(plus_w - 4.0, r.height() - 2.0),
                                    );
                                    let in_gutter = pointer.is_some_and(|p| p.x < gx + gutter);
                                    if in_gutter {
                                        painter.rect_filled(plus, 3.0, t.accent);
                                        painter.text(
                                            plus.center(),
                                            Align2::CENTER_CENTER,
                                            "+",
                                            mono.clone(),
                                            t.on_accent,
                                        );
                                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                        if pressed {
                                            press_at = Some(a);
                                        }
                                    }
                                }
                            }
                            Slot::Fold(a, b) => {
                                painter.rect_filled(r, 0.0, t.raised);
                                let label = format!("{} lignes inchangées", b - a);
                                painter.text(
                                    pos2(body_x, r.center().y),
                                    Align2::LEFT_CENTER,
                                    label,
                                    small.clone(),
                                    t.ink_muted,
                                );
                                let resp =
                                    ui.interact(r, ui.id().with(("fold", *a)), Sense::click());
                                if resp.clicked() {
                                    acts.push(Act::Expand(*a));
                                }
                                if resp.hovered() {
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                            }
                            Slot::Gap(n) => {
                                painter.text(
                                    pos2(body_x, r.center().y),
                                    Align2::LEFT_CENTER,
                                    format!("… {n} lignes non modifiées hors diff"),
                                    small.clone(),
                                    t.ink_faint,
                                );
                            }
                            Slot::Thread => {
                                let box_r = Rect::from_min_max(
                                    pos2(body_x + pin, r.top() + 3.0),
                                    pos2(area.left() + pin + width - PAD_X, r.bottom() - 3.0),
                                );
                                painter.rect_filled(box_r, 4.0, t.card);
                                painter.rect_stroke(
                                    box_r,
                                    4.0,
                                    egui::Stroke::new(1.0, t.line),
                                    egui::StrokeKind::Inside,
                                );
                                if let Some(g) = galley {
                                    painter.galley(
                                        box_r.min + vec2(8.0, 5.0),
                                        g.clone(),
                                        t.ink_soft,
                                    );
                                }
                            }
                            Slot::Ann(ai) => {
                                let a = &rs.anns[*ai];
                                let stale = rs.stale.contains(&a.id);
                                let box_r = Rect::from_min_max(
                                    pos2(body_x + pin, r.top() + 3.0),
                                    pos2(area.left() + pin + width - PAD_X, r.bottom() - 3.0),
                                );
                                painter.rect_filled(box_r, 4.0, t.card);
                                painter.rect_stroke(
                                    box_r,
                                    4.0,
                                    egui::Stroke::new(1.0, t.accent),
                                    egui::StrokeKind::Inside,
                                );
                                let (word, tone) = if stale {
                                    ("obsolète", Tone::Danger)
                                } else {
                                    status_word(a.status)
                                };
                                let lines = if a.start < a.end {
                                    format!("lignes {}-{}", a.start, a.end)
                                } else {
                                    format!("ligne {}", a.end)
                                };
                                let head = if galley.is_none() {
                                    let first = a.text.lines().next().unwrap_or("");
                                    let cut: String = first.chars().take(70).collect();
                                    format!("{word} · {lines} · {cut}")
                                } else {
                                    format!("{word} · {lines}")
                                };
                                painter.text(
                                    box_r.min + vec2(8.0, HEADER_H / 2.0 - 2.0),
                                    Align2::LEFT_CENTER,
                                    head,
                                    small.clone(),
                                    tone.color(),
                                );
                                if let Some(g) = galley {
                                    painter.galley(
                                        box_r.min + vec2(8.0, HEADER_H - 4.0),
                                        g.clone(),
                                        t.ink,
                                    );
                                }
                                if a.status == Status::Draft {
                                    let b = Rect::from_min_size(
                                        pos2(box_r.right() - 150.0, box_r.top() + 2.0),
                                        vec2(144.0, 20.0),
                                    );
                                    let mut bui =
                                        ui.new_child(egui::UiBuilder::new().max_rect(b).layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                        ));
                                    if bui.small_button("Supprimer").clicked() {
                                        acts.push(Act::Delete(a.id));
                                    }
                                    if !stale && bui.small_button("Modifier").clicked() {
                                        acts.push(Act::Edit(a.id));
                                    }
                                }
                            }
                            Slot::Editor => {
                                let Some(ed) = editor.as_mut() else { continue };
                                let box_r = Rect::from_min_max(
                                    pos2(body_x + pin, r.top() + 3.0),
                                    pos2(area.left() + pin + width - PAD_X, r.bottom() - 3.0),
                                );
                                painter.rect_filled(box_r, 4.0, t.panel);
                                painter.rect_stroke(
                                    box_r,
                                    4.0,
                                    egui::Stroke::new(1.0, t.accent),
                                    egui::StrokeKind::Inside,
                                );
                                let mut eui = ui.new_child(
                                    egui::UiBuilder::new()
                                        .max_rect(box_r.shrink(8.0))
                                        .layout(egui::Layout::top_down(egui::Align::Min)),
                                );
                                let lines = if ed.start < ed.end {
                                    format!("Annoter les lignes {}-{}", ed.start, ed.end)
                                } else {
                                    format!("Annoter la ligne {}", ed.end)
                                };
                                eui.label(RichText::new(lines).small().color(t.ink_muted));
                                let te = eui.add(
                                    egui::TextEdit::multiline(&mut ed.text)
                                        .hint_text("Commentaire (markdown)")
                                        .desired_rows(2)
                                        .desired_width(f32::INFINITY),
                                );
                                if !ed.focused {
                                    te.request_focus();
                                    ed.focused = true;
                                }
                                eui.horizontal(|ui| {
                                    if ui::primary_button(ui, "Enregistrer").clicked()
                                        && !ed.text.trim().is_empty()
                                    {
                                        acts.push(Act::Save);
                                    }
                                    if ui.button("Annuler").clicked() {
                                        acts.push(Act::Cancel);
                                    }
                                });
                            }
                        }
                    }
                }
            }
        });

    rs.editor = editor;
    rs.hover = hover_now.map(|a| (name.to_string(), a));

    let released = ui.input(|i| i.pointer.primary_released());
    let line_text = |side: Side, n: u32| {
        idx.get(&(side, n))
            .map(|i| rows[*i].text.clone())
            .unwrap_or_default()
    };
    if let Some(a) = press_at {
        match rs.last.clone() {
            Some((p, l)) if shift && p == name => {
                let s = span(l, a);
                rs.open_editor(name, s, line_text(s.side, s.end), None);
                rs.drag = None;
            }
            _ => {
                rs.drag = Some((name.into(), a));
                rs.drag_end = Some(a);
                rs.last = Some((name.into(), a));
            }
        }
    }
    if rs.drag.as_ref().is_some_and(|(p, _)| p == name) {
        if let Some(h) = hover_now.filter(|h| rs.drag.as_ref().is_some_and(|d| d.1 .0 == h.0)) {
            rs.drag_end = Some(h);
        }
        ui.ctx().request_repaint();
        if released {
            if let (Some((_, a)), Some(b)) = (rs.drag.take(), rs.drag_end.take()) {
                let s = span(a, b);
                rs.open_editor(name, s, line_text(s.side, s.end), None);
            }
        }
    }
    let c_key = ui.input(|i| i.key_pressed(egui::Key::C) && !i.modifiers.any());
    if c_key && !ui.ctx().wants_keyboard_input() && rs.editor.is_none() {
        if let Some(a) = hover_now {
            let s = span(a, a);
            rs.open_editor(name, s, line_text(a.0, a.1), None);
        }
    }

    for act in acts {
        match act {
            Act::Expand(a) => {
                rs.expanded.entry(name.into()).or_default().insert(a);
            }
            Act::Cancel => rs.editor = None,
            Act::Delete(id) => {
                rs.anns.retain(|a| a.id != id);
                rs.dirty = true;
            }
            Act::Edit(id) => {
                if let Some(a) = rs.anns.iter().find(|a| a.id == id).cloned() {
                    let (s, e) = rs.eff.get(&id).copied().unwrap_or((a.start, a.end));
                    let sp = Span {
                        side: a.side,
                        start: s,
                        end: e,
                    };
                    rs.open_editor(name, sp, a.line_text.clone(), Some(&a));
                }
            }
            Act::Save => {
                if let Some(ed) = rs.editor.take() {
                    match ed
                        .edit
                        .and_then(|id| rs.anns.iter_mut().find(|a| a.id == id))
                    {
                        Some(a) => a.text = ed.text,
                        None => {
                            let id = rs.next_id();
                            rs.anns.push(Annotation {
                                id,
                                path: ed.path,
                                side: ed.side,
                                start: ed.start,
                                end: ed.end,
                                text: ed.text,
                                line_text: ed.line_text,
                                status: Status::Draft,
                                comment_id: None,
                            });
                        }
                    }
                    rs.dirty = true;
                }
            }
        }
    }
    rs.parsed.insert(name.into(), parsed);
}

fn vp_hit(ui: &Ui, p: egui::Pos2) -> bool {
    ui.clip_rect().contains(p)
}

fn act_id(repo: &str, number: u64, ann: u64) -> String {
    format!("ann-pub:{repo}#{number}:{ann}")
}

fn fix_id(repo: &str, number: u64) -> String {
    format!("ann-fix:{repo}#{number}")
}

fn mark(rs: &mut ReviewState, id: u64, status: Status, comment_id: Option<u64>) {
    if let Some(a) = rs.anns.iter_mut().find(|a| a.id == id) {
        a.status = status;
        if comment_id.is_some() {
            a.comment_id = comment_id;
        }
        rs.dirty = true;
    }
}

fn drive(cx: &mut Cx, rs: &mut ReviewState, repo: &str, number: u64) {
    let Some(mut b) = rs.batch.take() else {
        return;
    };
    let mut failure: Option<String> = None;
    for id in b.ids.clone() {
        if b.posted.contains_key(&id) {
            continue;
        }
        let aid = act_id(repo, number, id);
        if let Some(c) = cx
            .actions
            .take_result(&aid)
            .and_then(|v| v.get("id").and_then(Value::as_u64))
        {
            b.posted.insert(id, c);
            mark(rs, id, Status::Published, Some(c));
        } else if let ActionState::Failed(e) = cx.action_state(&aid) {
            failure = Some(format!("Publication refusée : {e}"));
        }
    }
    if let Some(e) = failure {
        rs.error = Some(e);
        return;
    }
    if b.posted.len() < b.ids.len() {
        rs.batch = Some(b);
        return;
    }
    if b.mode == Mode::Publish {
        cx.toast_ok("Annotations publiées sur GitHub");
        return;
    }
    let comment_ids: Vec<u64> = b
        .ids
        .iter()
        .filter_map(|i| b.posted.get(i))
        .copied()
        .collect();
    let fid = fix_id(repo, number);
    if b.fix_sent {
        if let Some(sid) = cx.actions.take_result(&fid).and_then(|v| {
            v.get("session_id")
                .and_then(Value::as_str)
                .map(str::to_string)
        }) {
            for id in &b.ids {
                mark(rs, *id, Status::Sent, None);
            }
            rs.session = Some(sid);
            cx.toast_ok("Annotations envoyées à l'agent");
            return;
        }
        if let ActionState::Failed(e) = cx.action_state(&fid) {
            rs.error = Some(format!(
                "Commentaires publiés, session non lancée : {e}. Utilisez « Renvoyer à l'agent »."
            ));
            return;
        }
    } else {
        let threads = rs
            .detail
            .as_ref()
            .map(|d| d.threads.as_slice())
            .unwrap_or(&[]);
        if let Some(t) = thread_ids(&comment_ids, threads) {
            cx.post(
                &fid,
                "/prs/fix",
                Some(super::pr_logic::fix_body(repo, number, &t, &[], &b.note)),
                None,
            );
            b.fix_sent = true;
        } else if b.last_poll.elapsed() >= POLL {
            cx.invalidate(&format!("prs/detail/{repo}/{number}"));
            b.last_poll = Instant::now();
        }
    }
    cx.ctx.request_repaint_after(Duration::from_millis(500));
    rs.batch = Some(b);
}

fn start(cx: &mut Cx, rs: &mut ReviewState, repo: &str, number: u64, mode: Mode) {
    let ids: Vec<u64> = pending(&rs.anns)
        .into_iter()
        .filter(|a| !rs.stale.contains(&a.id))
        .map(|a| a.id)
        .collect();
    if ids.is_empty() {
        return;
    }
    for a in rs.anns.iter().filter(|a| ids.contains(&a.id)) {
        let sp = rs.eff.get(&a.id).copied().unwrap_or((a.start, a.end));
        cx.post(
            &act_id(repo, number, a.id),
            "/prs/review-comments",
            Some(comment_body(repo, number, a, sp)),
            None,
        );
    }
    rs.error = None;
    rs.batch = Some(Batch {
        mode,
        ids,
        posted: HashMap::new(),
        note: std::mem::take(&mut rs.note),
        fix_sent: false,
        last_poll: Instant::now(),
    });
}

pub fn batch_bar(ui: &mut Ui, cx: &mut Cx, rs: &mut ReviewState, repo: &str, number: u64) {
    drive(cx, rs, repo, number);
    let n = pending(&rs.anns).len();
    if n == 0 && rs.batch.is_none() && rs.error.is_none() && rs.session.is_none() {
        return;
    }
    ui.add_space(BAR_H + 8.0);
    let t = theme::get();
    let clip = ui.clip_rect();
    let col = ui.max_rect();
    let pos = pos2(col.left(), clip.bottom() - BAR_H - 8.0);
    let w = col.width().max(240.0);
    let stale = rs.stale.len();
    let ready = pending(&rs.anns)
        .iter()
        .filter(|a| !rs.stale.contains(&a.id))
        .count();
    let ctx = cx.ctx.clone();
    egui::Area::new(egui::Id::new(("annotation-bar", repo, number)))
        .order(egui::Order::Foreground)
        .fixed_pos(pos)
        .show(&ctx, |ui| {
            egui::Frame::new()
                .fill(t.panel)
                .stroke(egui::Stroke::new(1.0, t.line_strong))
                .corner_radius(theme::RADIUS)
                .inner_margin(10)
                .show(ui, |ui| {
                    ui.set_width(w - 22.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(format!("{n} annotation{}", super::util::plural(n)))
                                .family(theme::bold_family()),
                        );
                        if stale > 0 {
                            ui.colored_label(
                                Tone::Danger.color(),
                                format!(
                                    "{stale} obsolète{} (ignorée{})",
                                    super::util::plural(stale),
                                    super::util::plural(stale)
                                ),
                            );
                        }
                        ui.add(
                            egui::TextEdit::singleline(&mut rs.note)
                                .hint_text("Note globale pour l'agent (facultatif)")
                                .desired_width(ui.available_width().max(160.0)),
                        );
                    });
                    let busy = rs.batch.is_some();
                    ui.horizontal_wrapped(|ui| {
                        if busy {
                            if let Some(b) = &rs.batch {
                                ui::muted(
                                    ui,
                                    &format!("Publication {}/{}…", b.posted.len(), b.ids.len()),
                                );
                            }
                        } else if ready > 0 {
                            if rs.can_fix
                                && ui::confirm_button(
                                    ui,
                                    "ann-fix",
                                    "Envoyer à l'agent",
                                    Tone::Warn,
                                )
                            {
                                start(cx, rs, repo, number, Mode::Fix);
                            }
                            if ui::confirm_button(
                                ui,
                                "ann-publish",
                                "Publier sur GitHub",
                                Tone::Warn,
                            ) {
                                start(cx, rs, repo, number, Mode::Publish);
                            }
                        }
                    });
                    if let Some(e) = &rs.error {
                        ui.colored_label(Tone::Danger.color(), e);
                    }
                    if rs.session.is_some() {
                        super::pr_tab::fix_session_row(ui, cx, repo, number, rs.session.as_deref());
                    }
                });
        });
}
