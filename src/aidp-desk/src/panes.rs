//! Split panes: a binary tree of leaves, each leaf owning its own `Nav` + `Pages` (so two issue pages, two terminals...).
//! Invariant: the focused leaf's `Nav` lives in `App::nav` (shell, palette, shortcuts, breadcrumb keep working
//! unchanged); every other leaf keeps its own in its slot. Focus changes swap them.
use crate::cx::Cx;
use crate::nav::{Nav, Route, TermRequest};
use crate::pages::Pages;
use crate::theme;
use egui::{pos2, vec2, Rect, Sense, Ui, UiBuilder};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub const PREF: &str = "panes/layout";
const MIN_RATIO: f32 = 0.1;
const MIN_PANE_W: f32 = 380.0;
const MIN_PANE_PX: f32 = 160.0;
const GRIP: f32 = 8.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Dir {
    /// Side by side.
    Right,
    /// Stacked.
    Down,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
    Up,
    Down,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaneCmd {
    Split(Dir),
    Close,
    Focus(Side),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Node {
    Leaf(u32),
    Split {
        dir: Dir,
        ratio: f32,
        a: Box<Node>,
        b: Box<Node>,
    },
}

/// `(first, grip, second)` rectangles of a split.
fn split_rects(r: Rect, dir: Dir, ratio: f32) -> (Rect, Rect, Rect) {
    let ratio = ratio.clamp(MIN_RATIO, 1.0 - MIN_RATIO);
    match dir {
        Dir::Right => {
            let x = r.left() + (r.width() * ratio).round();
            (
                Rect::from_min_max(r.min, pos2(x - GRIP / 2.0, r.bottom())),
                Rect::from_min_max(
                    pos2(x - GRIP / 2.0, r.top()),
                    pos2(x + GRIP / 2.0, r.bottom()),
                ),
                Rect::from_min_max(pos2(x + GRIP / 2.0, r.top()), r.max),
            )
        }
        Dir::Down => {
            let y = r.top() + (r.height() * ratio).round();
            (
                Rect::from_min_max(r.min, pos2(r.right(), y - GRIP / 2.0)),
                Rect::from_min_max(
                    pos2(r.left(), y - GRIP / 2.0),
                    pos2(r.right(), y + GRIP / 2.0),
                ),
                Rect::from_min_max(pos2(r.left(), y + GRIP / 2.0), r.max),
            )
        }
    }
}

impl Node {
    pub fn leaves(&self, out: &mut Vec<u32>) {
        match self {
            Node::Leaf(i) => out.push(*i),
            Node::Split { a, b, .. } => {
                a.leaves(out);
                b.leaves(out);
            }
        }
    }
    fn first(&self) -> u32 {
        match self {
            Node::Leaf(i) => *i,
            Node::Split { a, .. } => a.first(),
        }
    }
    /// Replaces leaf `id` by a split holding it and `new`; false when `id` is not in the tree.
    pub fn split(&mut self, id: u32, dir: Dir, new: u32) -> bool {
        match self {
            Node::Leaf(i) if *i == id => {
                *self = Node::Split {
                    dir,
                    ratio: 0.5,
                    a: Box::new(Node::Leaf(id)),
                    b: Box::new(Node::Leaf(new)),
                };
                true
            }
            Node::Leaf(_) => false,
            Node::Split { a, b, .. } => a.split(id, dir, new) || b.split(id, dir, new),
        }
    }
    /// Removes leaf `id`; its sibling takes the space. False for the last leaf or an unknown id.
    pub fn close(&mut self, id: u32) -> bool {
        let Node::Split { a, b, .. } = self else {
            return false;
        };
        let kept = match (&**a, &**b) {
            (Node::Leaf(i), k) if *i == id => Some(k.clone()),
            (k, Node::Leaf(i)) if *i == id => Some(k.clone()),
            _ => None,
        };
        if let Some(k) = kept {
            *self = k;
            return true;
        }
        a.close(id) || b.close(id)
    }
    /// Leaf rectangles inside `r`.
    pub fn rects(&self, r: Rect, out: &mut Vec<(u32, Rect)>) {
        match self {
            Node::Leaf(i) => out.push((*i, r)),
            Node::Split { dir, ratio, a, b } => {
                let (ra, _, rb) = split_rects(r, *dir, *ratio);
                a.rects(ra, out);
                b.rects(rb, out);
            }
        }
    }
}

/// Nearest leaf from `from` towards `side`, among the leaf rectangles (overlapping on the other axis first).
pub fn neighbour(rects: &[(u32, Rect)], from: u32, side: Side) -> Option<u32> {
    let cur = rects.iter().find(|(i, _)| *i == from)?.1;
    let (horiz, sign) = match side {
        Side::Left => (true, -1.0),
        Side::Right => (true, 1.0),
        Side::Up => (false, -1.0),
        Side::Down => (false, 1.0),
    };
    let c = cur.center();
    rects
        .iter()
        .filter(|(i, _)| *i != from)
        .filter_map(|(i, r)| {
            let d = if horiz {
                r.center().x - c.x
            } else {
                r.center().y - c.y
            } * sign;
            let overlap = if horiz {
                r.top() < cur.bottom() && r.bottom() > cur.top()
            } else {
                r.left() < cur.right() && r.right() > cur.left()
            };
            (d > 0.0 && overlap).then_some((*i, d))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

#[derive(Serialize, Deserialize)]
struct Saved {
    tree: Node,
    focus: u32,
    routes: Vec<(u32, String)>,
}

struct Slot {
    nav: Nav,
    pages: Pages,
}

pub struct Panes {
    tree: Node,
    focus: u32,
    next: u32,
    slots: HashMap<u32, Slot>,
    root: Rect,
}

fn slot(id: u32) -> Slot {
    Slot {
        nav: Nav::default(),
        pages: Pages::new(id),
    }
}

impl Panes {
    /// One pane; `saved` (the pref) restores the layout, the focused route going into `nav`.
    pub fn restore(saved: Option<&str>, nav: &mut Nav) -> Panes {
        let parsed = saved.and_then(|s| serde_json::from_str::<Saved>(s).ok());
        let mut p = Panes {
            tree: Node::Leaf(0),
            focus: 0,
            next: 1,
            slots: HashMap::from([(0, slot(0))]),
            root: Rect::NOTHING,
        };
        let Some(s) = parsed else {
            return p;
        };
        let mut ids = Vec::new();
        s.tree.leaves(&mut ids);
        let mut uniq = ids.clone();
        uniq.sort_unstable();
        uniq.dedup();
        if uniq.len() != ids.len() {
            return p;
        }
        p.focus = if ids.contains(&s.focus) {
            s.focus
        } else {
            ids[0]
        };
        p.next = uniq.last().map_or(0, |m| m + 1);
        p.slots = ids.iter().map(|i| (*i, slot(*i))).collect();
        p.tree = s.tree;
        for (id, r) in s.routes {
            let route = Route::from_pref(&r);
            if id == p.focus {
                nav.go(route);
            } else if let Some(sl) = p.slots.get_mut(&id) {
                sl.nav.go(route);
            }
        }
        p
    }

    pub fn len(&self) -> usize {
        self.slots.len()
    }

    /// The pref value; the focused route is `nav.route`.
    pub fn snapshot(&self, nav: &Nav) -> String {
        let mut ids = Vec::new();
        self.tree.leaves(&mut ids);
        let routes = ids
            .iter()
            .map(|i| {
                let r = if *i == self.focus {
                    &nav.route
                } else {
                    &self.slots[i].nav.route
                };
                (*i, r.to_pref())
            })
            .collect();
        serde_json::to_string(&Saved {
            tree: self.tree.clone(),
            focus: self.focus,
            routes,
        })
        .unwrap_or_default()
    }

    /// Makes `id` the focused pane: its `Nav` goes into `nav`, the previous one back into its slot.
    pub fn focus(&mut self, id: u32, nav: &mut Nav) {
        if id == self.focus || !self.slots.contains_key(&id) {
            return;
        }
        if let Some(old) = self.slots.get_mut(&self.focus) {
            std::mem::swap(&mut old.nav, nav);
        }
        if let Some(new) = self.slots.get_mut(&id) {
            std::mem::swap(&mut new.nav, nav);
        }
        self.focus = id;
    }

    /// New pane after the focused one, showing `route` (queued terminal request included), and focused.
    pub fn open(&mut self, dir: Dir, route: Route, term: Option<TermRequest>, nav: &mut Nav) {
        let id = self.next;
        self.next += 1;
        if !self.tree.split(self.focus, dir, id) {
            return;
        }
        let mut sl = slot(id);
        sl.nav.go(route);
        sl.nav.pending_terminal = term;
        self.slots.insert(id, sl);
        self.focus(id, nav);
    }

    pub fn close(&mut self, nav: &mut Nav) {
        let gone = self.focus;
        let mut order = Vec::new();
        self.tree.leaves(&mut order);
        if !self.tree.close(gone) {
            return;
        }
        let at = order.iter().position(|i| *i == gone).unwrap_or(0);
        let next = if at > 0 { order[at - 1] } else { order[1] };
        self.focus(next, nav);
        self.slots.remove(&gone);
        crate::pages::terminal::forget_slot(gone);
    }

    pub fn run(&mut self, cmd: PaneCmd, nav: &mut Nav) {
        match cmd {
            PaneCmd::Split(d) => {
                let r = nav.route.clone();
                self.open(d, r, None, nav)
            }
            PaneCmd::Close => self.close(nav),
            PaneCmd::Focus(s) => {
                let mut rects = Vec::new();
                self.tree.rects(self.root, &mut rects);
                if let Some(i) = neighbour(&rects, self.focus, s) {
                    self.focus(i, nav);
                }
            }
        }
    }

    pub fn show(&mut self, ui: &mut Ui, cx: &mut Cx) {
        let root = ui.available_rect_before_wrap();
        let multi = self.slots.len() > 1;
        self.root = root;
        let mut clicked = None;
        let Panes {
            tree, focus, slots, ..
        } = self;
        draw(tree, root, ui, cx, slots, *focus, multi, &mut clicked);
        ui.advance_cursor_after_rect(root);
        if let Some(i) = clicked {
            self.focus(i, cx.nav);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw(
    node: &mut Node,
    rect: Rect,
    ui: &mut Ui,
    cx: &mut Cx,
    slots: &mut HashMap<u32, Slot>,
    focus: u32,
    multi: bool,
    clicked: &mut Option<u32>,
) {
    let t = theme::get();
    match node {
        Node::Leaf(id) => {
            let id = *id;
            let Some(sl) = slots.get_mut(&id) else {
                return;
            };
            let inner = rect.shrink2(vec2(theme::PAGE_MARGIN as f32, theme::PAD));
            let mut child = ui.new_child(
                UiBuilder::new()
                    .max_rect(inner)
                    .id_salt(("pane", id))
                    .layout(egui::Layout::top_down(egui::Align::Min)),
            );
            child.set_clip_rect(rect.intersect(ui.clip_rect()));
            let focused = id == focus;
            if !focused {
                std::mem::swap(cx.nav, &mut sl.nav);
            }
            if inner.width() < MIN_PANE_W {
                egui::ScrollArea::horizontal()
                    .id_salt("pane-x")
                    .auto_shrink(false)
                    .show(&mut child, |ui| {
                        ui.set_min_width(MIN_PANE_W);
                        sl.pages.show(ui, cx);
                    });
            } else {
                sl.pages.show(&mut child, cx);
            }
            if !focused {
                std::mem::swap(cx.nav, &mut sl.nav);
            }
            if multi {
                if focused {
                    ui.painter().rect_stroke(
                        rect.shrink(0.5),
                        0.0,
                        egui::Stroke::new(1.0, t.accent.gamma_multiply(0.55)),
                        egui::StrokeKind::Inside,
                    );
                }
                let pressed = ui.input(|i| i.pointer.any_pressed());
                if pressed
                    && ui
                        .input(|i| i.pointer.interact_pos())
                        .is_some_and(|p| rect.contains(p) && ui.clip_rect().contains(p))
                {
                    *clicked = Some(id);
                }
            }
        }
        Node::Split { dir, ratio, a, b } => {
            let (ra, grip, rb) = split_rects(rect, *dir, *ratio);
            let gid = ui.id().with(("grip", b.first()));
            let r = ui.interact(grip, gid, Sense::drag());
            if r.dragged() {
                if let Some(p) = r.interact_pointer_pos() {
                    let (pos, lo, len) = match dir {
                        Dir::Right => (p.x, rect.left(), rect.width()),
                        Dir::Down => (p.y, rect.top(), rect.height()),
                    };
                    let min = (MIN_PANE_PX / len).clamp(MIN_RATIO, 0.5);
                    *ratio = ((pos - lo) / len).clamp(min, 1.0 - min);
                }
            }
            if r.hovered() || r.dragged() {
                ui.ctx().set_cursor_icon(match dir {
                    Dir::Right => egui::CursorIcon::ResizeHorizontal,
                    Dir::Down => egui::CursorIcon::ResizeVertical,
                });
            }
            let c = if r.hovered() || r.dragged() {
                t.accent
            } else {
                t.line
            };
            let s = egui::Stroke::new(1.0, c);
            match dir {
                Dir::Right => ui.painter().vline(grip.center().x, grip.y_range(), s),
                Dir::Down => ui.painter().hline(grip.x_range(), grip.center().y, s),
            };
            draw(a, ra, ui, cx, slots, focus, multi, clicked);
            draw(b, rb, ui, cx, slots, focus, multi, clicked);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn leaves(n: &Node) -> Vec<u32> {
        let mut v = Vec::new();
        n.leaves(&mut v);
        v
    }

    fn area() -> Rect {
        Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, 600.0))
    }

    #[test]
    fn split_and_close() {
        let mut n = Node::Leaf(0);
        assert!(n.split(0, Dir::Right, 1));
        assert!(n.split(1, Dir::Down, 2));
        assert_eq!(leaves(&n), [0, 1, 2]);
        assert!(!n.split(9, Dir::Right, 3));
        assert!(n.close(1));
        assert_eq!(leaves(&n), [0, 2]);
        assert!(n.close(0));
        assert_eq!(n, Node::Leaf(2));
        assert!(!n.close(2), "last pane stays");
        assert!(!n.close(7));
    }

    #[test]
    fn focus_move() {
        let mut n = Node::Leaf(0);
        n.split(0, Dir::Right, 1);
        n.split(1, Dir::Down, 2);
        let mut r = Vec::new();
        n.rects(area(), &mut r);
        assert_eq!(neighbour(&r, 0, Side::Right), Some(1), "first of the stack");
        assert_eq!(neighbour(&r, 1, Side::Down), Some(2));
        assert_eq!(neighbour(&r, 2, Side::Left), Some(0));
        assert_eq!(neighbour(&r, 2, Side::Down), None);
        assert_eq!(neighbour(&r, 0, Side::Left), None);
        assert_eq!(neighbour(&r, 0, Side::Up), None);
    }

    #[test]
    fn ratio_clamped() {
        let (a, _, b) = split_rects(area(), Dir::Right, 0.0);
        assert!(a.width() >= 90.0 && b.width() > a.width());
        let (a, _, b) = split_rects(area(), Dir::Down, 5.0);
        assert!(b.height() >= 50.0 && a.height() > b.height());
    }

    #[test]
    fn save_restore_and_fallback() {
        let mut nav = Nav::default();
        nav.go(Route::Board);
        let mut p = Panes::restore(None, &mut nav);
        p.open(Dir::Right, Route::Issue("GH-1".into()), None, &mut nav);
        p.open(Dir::Down, Route::Terminal, None, &mut nav);
        assert_eq!(
            (p.len(), p.focus, nav.route.clone()),
            (3, 2, Route::Terminal)
        );
        let s = p.snapshot(&nav);
        let mut nav2 = Nav::default();
        let q = Panes::restore(Some(&s), &mut nav2);
        assert_eq!((q.len(), q.focus, nav2.route), (3, 2, Route::Terminal));
        assert_eq!(q.slots[&1].nav.route, Route::Issue("GH-1".into()));
        assert_eq!(q.slots[&0].nav.route, Route::Board);
        let bad = s
            .replace("\"Terminal\"", "\"Nope\"")
            .replace("issue:GH-1", "zzz");
        let mut nav3 = Nav::default();
        let r = Panes::restore(Some(&bad), &mut nav3);
        assert_eq!(
            (nav3.route, r.slots[&1].nav.route.clone()),
            (Route::Board, Route::Board)
        );
        let mut nav4 = Nav::default();
        assert_eq!(Panes::restore(Some("garbage"), &mut nav4).len(), 1);
    }

    #[test]
    fn close_refocuses() {
        let mut nav = Nav::default();
        nav.go(Route::Board);
        let mut p = Panes::restore(None, &mut nav);
        p.open(Dir::Right, Route::Inbox, None, &mut nav);
        assert_eq!(nav.route, Route::Inbox);
        p.close(&mut nav);
        assert_eq!((p.len(), p.focus, nav.route.clone()), (1, 0, Route::Board));
        p.close(&mut nav);
        assert_eq!(p.len(), 1);
    }
}
