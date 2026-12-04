//! Split panes: a binary tree of leaves, each leaf owning its own `Nav` + `Pages` (so two issue pages, two terminals...).
//! Invariant: the focused leaf's `Nav` lives in `App::nav` (shell, palette, shortcuts, breadcrumb keep working
//! unchanged); every other leaf keeps its own in its slot. Focus changes swap them.
use crate::cx::Cx;
use crate::nav::{Nav, Route, SessionRequest};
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
    Maximize,
    NewTab,
    NextTab,
    PrevTab,
}

/// Where a dragged tab lands on a pane: its centre (as a tab) or an edge (a new split on that side).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zone {
    Center,
    Edge(Side),
}

/// Drop zone under `p` in `r`: the nearest edge when within a quarter of the size of it, else the centre.
pub fn zone(r: Rect, p: egui::Pos2) -> Zone {
    let (dx, dy) = ((p.x - r.left()) / r.width(), (p.y - r.top()) / r.height());
    let (side, d) = [
        (Side::Left, dx),
        (Side::Right, 1.0 - dx),
        (Side::Up, dy),
        (Side::Down, 1.0 - dy),
    ]
    .into_iter()
    .min_by(|a, b| a.1.total_cmp(&b.1))
    .unwrap();
    if d < 0.25 {
        Zone::Edge(side)
    } else {
        Zone::Center
    }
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
        self.dock(id, dir, new, false)
    }
    /// Like `split`, `new` going first (left / top) when `before`.
    pub fn dock(&mut self, id: u32, dir: Dir, new: u32, before: bool) -> bool {
        match self {
            Node::Leaf(i) if *i == id => {
                let (old, new) = (Box::new(Node::Leaf(id)), Box::new(Node::Leaf(new)));
                let (a, b) = if before { (new, old) } else { (old, new) };
                *self = Node::Split {
                    dir,
                    ratio: 0.5,
                    a,
                    b,
                };
                true
            }
            Node::Leaf(_) => false,
            Node::Split { a, b, .. } => {
                a.dock(id, dir, new, before) || b.dock(id, dir, new, before)
            }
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

/// One pane saved: its tab slot ids and the active tab.
#[derive(Clone, Serialize, Deserialize)]
struct SavedPane {
    id: u32,
    tabs: Vec<u32>,
    active: usize,
}

/// `tabs` is absent in layouts saved before tabs existed: each leaf is then a pane with one tab of the same id.
#[derive(Serialize, Deserialize)]
struct Saved {
    tree: Node,
    focus: u32,
    /// `(slot id, route)`.
    routes: Vec<(u32, String)>,
    #[serde(default)]
    tabs: Vec<SavedPane>,
}

/// What a tab is: its own `Nav` and pages.
struct Slot {
    nav: Nav,
    pages: Pages,
}

/// A leaf of the tree: tabs (slot ids) and the active one.
struct Pane {
    tabs: Vec<u32>,
    active: usize,
}

impl Pane {
    fn single(slot: u32) -> Pane {
        Pane {
            tabs: vec![slot],
            active: 0,
        }
    }
    fn slot(&self) -> u32 {
        self.tabs[self.active]
    }
    /// Keeps the active index valid after the tab at `removed` left.
    fn fix_active(&mut self, removed: usize) {
        if removed < self.active {
            self.active -= 1;
        }
        self.active = self.active.min(self.tabs.len().saturating_sub(1));
    }
}

/// Side-by-side needs room for two panes; a known-narrow pane stacks instead.
fn split_dir(dir: Dir, pane_w: Option<f32>) -> Dir {
    match pane_w {
        Some(w) if dir == Dir::Right && w > 0.0 && w < 2.0 * MIN_PANE_W => Dir::Down,
        _ => dir,
    }
}

/// Pane ids and slot ids come from the same counter (an old layout has pane id == slot id).
/// The active slot of the focused pane has its `Nav` in `App::nav`.
pub struct Panes {
    tree: Node,
    focus: u32,
    next: u32,
    panes: HashMap<u32, Pane>,
    slots: HashMap<u32, Slot>,
    root: Rect,
    /// Shows only the focused pane (not saved).
    maximized: bool,
    /// Tab being dragged: (pane, slot).
    drag: Option<(u32, u32)>,
}

fn slot() -> Slot {
    Slot {
        nav: Nav::default(),
        pages: Pages::new(),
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
            panes: HashMap::from([(0, Pane::single(0))]),
            slots: HashMap::from([(0, slot())]),
            root: Rect::NOTHING,
            maximized: false,
            drag: None,
        };
        let Some(s) = parsed else {
            return p;
        };
        let mut ids = Vec::new();
        s.tree.leaves(&mut ids);
        let panes: HashMap<u32, Pane> = if s.tabs.is_empty() {
            ids.iter().map(|i| (*i, Pane::single(*i))).collect()
        } else {
            s.tabs
                .iter()
                .map(|t| {
                    let active = t.active.min(t.tabs.len().saturating_sub(1));
                    (
                        t.id,
                        Pane {
                            tabs: t.tabs.clone(),
                            active,
                        },
                    )
                })
                .collect()
        };
        let mut uniq = ids.clone();
        uniq.sort_unstable();
        uniq.dedup();
        let mut all: Vec<u32> = panes.values().flat_map(|q| q.tabs.clone()).collect();
        let n = all.len();
        all.sort_unstable();
        all.dedup();
        if uniq.len() != ids.len()
            || panes.len() != ids.len()
            || !ids
                .iter()
                .all(|i| panes.get(i).is_some_and(|q| !q.tabs.is_empty()))
            || all.len() != n
        {
            return p;
        }
        p.focus = if ids.contains(&s.focus) {
            s.focus
        } else {
            ids[0]
        };
        p.next = uniq
            .last()
            .copied()
            .max(all.last().copied())
            .map_or(0, |m| m.saturating_add(1));
        p.slots = all.iter().map(|i| (*i, slot())).collect();
        p.panes = panes;
        p.tree = s.tree;
        let fs = p.panes[&p.focus].slot();
        for (id, r) in s.routes {
            let route = Route::from_pref(&r);
            if id == fs {
                nav.go(route);
            } else if let Some(sl) = p.slots.get_mut(&id) {
                sl.nav.go(route);
            }
        }
        p
    }

    /// Number of panes.
    pub fn len(&self) -> usize {
        self.panes.len()
    }

    /// The pref value; the focused route is `nav.route`.
    pub fn snapshot(&self, nav: &Nav) -> String {
        let mut ids = Vec::new();
        self.tree.leaves(&mut ids);
        let fs = self.panes[&self.focus].slot();
        let routes = ids
            .iter()
            .flat_map(|i| self.panes[i].tabs.iter().copied())
            .map(|s| {
                let r = if s == fs {
                    &nav.route
                } else {
                    &self.slots[&s].nav.route
                };
                (s, r.to_pref())
            })
            .collect();
        let tabs = ids
            .iter()
            .map(|i| SavedPane {
                id: *i,
                tabs: self.panes[i].tabs.clone(),
                active: self.panes[i].active,
            })
            .collect();
        serde_json::to_string(&Saved {
            tree: self.tree.clone(),
            focus: self.focus,
            routes,
            tabs,
        })
        .unwrap_or_default()
    }

    /// Exchanges `nav` with the `Nav` stored in the focused active slot. Called once before and once after
    /// any change of focus / active tab / slot set, so the focused `Nav` is parked in its slot meanwhile.
    fn swap_focus(&mut self, nav: &mut Nav) {
        let s = self.panes[&self.focus].slot();
        if let Some(sl) = self.slots.get_mut(&s) {
            std::mem::swap(&mut sl.nav, nav);
        }
    }

    /// Makes pane `id` the focused one.
    pub fn focus(&mut self, id: u32, nav: &mut Nav) {
        if id == self.focus || !self.panes.contains_key(&id) {
            return;
        }
        self.swap_focus(nav);
        self.focus = id;
        self.swap_focus(nav);
    }

    /// Activates tab `idx` of pane `id` and focuses the pane.
    pub fn activate(&mut self, id: u32, idx: usize, nav: &mut Nav) {
        if self.panes.get(&id).is_none_or(|p| idx >= p.tabs.len()) {
            return;
        }
        self.swap_focus(nav);
        self.panes.get_mut(&id).unwrap().active = idx;
        self.focus = id;
        self.swap_focus(nav);
    }

    /// New tab (default page) in pane `id`, active and focused.
    pub fn new_tab(&mut self, id: u32, nav: &mut Nav) {
        if !self.panes.contains_key(&id) {
            return;
        }
        let s = self.next;
        self.next += 1;
        self.swap_focus(nav);
        self.slots.insert(s, slot());
        let p = self.panes.get_mut(&id).unwrap();
        p.tabs.push(s);
        p.active = p.tabs.len() - 1;
        self.focus = id;
        self.swap_focus(nav);
    }

    /// Next (`+1`) or previous (`-1`) tab of the focused pane, wrapping.
    fn cycle(&mut self, d: isize, nav: &mut Nav) {
        let p = &self.panes[&self.focus];
        let n = p.tabs.len() as isize;
        let idx = (p.active as isize + d).rem_euclid(n) as usize;
        self.activate(self.focus, idx, nav);
    }

    /// Polls all slots' background tasks (running terminals, pending worktrees) even when hidden.
    pub fn tick(&mut self, cx: &mut Cx) {
        for sl in self.slots.values_mut() {
            sl.pages.tick(cx);
        }
    }

    /// Closes tab `idx` of pane `id`; the last tab closes the pane (never the last pane).
    pub fn close_tab(&mut self, id: u32, idx: usize, nav: &mut Nav) {
        let Some(p) = self.panes.get(&id) else {
            return;
        };
        if idx >= p.tabs.len() {
            return;
        }
        if p.tabs.len() == 1 {
            return self.close_pane(id, nav);
        }
        self.swap_focus(nav);
        let p = self.panes.get_mut(&id).unwrap();
        let gone = p.tabs.remove(idx);
        p.fix_active(idx);
        let dest = p.slot();
        if let Some(mut removed) = self.slots.remove(&gone) {
            if let Some(surviving) = self.slots.get_mut(&dest) {
                surviving.pages.absorb_live_from(&mut removed.pages);
            }
        }
        self.swap_focus(nav);
    }

    /// Closes pane `id` with all its tabs; no-op for the last pane.
    pub fn close_pane(&mut self, id: u32, nav: &mut Nav) {
        let mut order = Vec::new();
        self.tree.leaves(&mut order);
        let Some(at) = order.iter().position(|i| *i == id) else {
            return;
        };
        if order.len() < 2 {
            return;
        }
        self.swap_focus(nav);
        self.tree.close(id);
        if self.focus == id {
            self.focus = if at > 0 { order[at - 1] } else { order[1] };
        }
        let dest_slot = self.panes[&self.focus].slot();
        if let Some(p) = self.panes.remove(&id) {
            for s in p.tabs {
                if let Some(mut removed) = self.slots.remove(&s) {
                    if let Some(surviving) = self.slots.get_mut(&dest_slot) {
                        surviving.pages.absorb_live_from(&mut removed.pages);
                    }
                }
            }
        }
        self.swap_focus(nav);
    }

    /// Moves tab `slot` of pane `from` onto pane `to`: its centre adds it as a tab, an edge splits `to` on that side.
    /// The sessions stay (same slot id). The destination gets the focus.
    pub fn move_tab(&mut self, from: u32, slot: u32, to: u32, z: Zone, nav: &mut Nav) {
        let (Some(src), true) = (self.panes.get(&from), self.panes.contains_key(&to)) else {
            return;
        };
        let Some(idx) = src.tabs.iter().position(|s| *s == slot) else {
            return;
        };
        if from == to && (z == Zone::Center || src.tabs.len() < 2) {
            return;
        }
        self.swap_focus(nav);
        let dest = match z {
            Zone::Center => {
                self.take_tab(from, idx);
                let p = self.panes.get_mut(&to).unwrap();
                p.tabs.push(slot);
                p.active = p.tabs.len() - 1;
                to
            }
            Zone::Edge(side) => {
                let id = self.next;
                let (dir, before) = match side {
                    Side::Left => (Dir::Right, true),
                    Side::Right => (Dir::Right, false),
                    Side::Up => (Dir::Down, true),
                    Side::Down => (Dir::Down, false),
                };
                // Docked first: a failed dock must not lose the tab.
                if !self.tree.dock(to, dir, id, before) {
                    self.swap_focus(nav);
                    return;
                }
                self.next += 1;
                self.take_tab(from, idx);
                self.panes.insert(id, Pane::single(slot));
                id
            }
        };
        self.maximized = false;
        if self.panes[&from].tabs.is_empty() {
            self.tree.close(from);
            self.panes.remove(&from);
        }
        self.focus = dest;
        self.swap_focus(nav);
    }

    fn take_tab(&mut self, from: u32, idx: usize) {
        let src = self.panes.get_mut(&from).unwrap();
        src.tabs.remove(idx);
        src.fix_active(idx);
    }

    /// True when a right split would become a down split (focused pane too narrow).
    pub fn split_right_stacks(&self) -> bool {
        self.focused_width()
            .is_some_and(|w| split_dir(Dir::Right, Some(w)) == Dir::Down)
    }

    fn focused_width(&self) -> Option<f32> {
        let mut rects = Vec::new();
        self.tree.rects(self.root, &mut rects);
        rects
            .iter()
            .find(|(i, _)| *i == self.focus)
            .map(|(_, r)| r.width())
            .filter(|w| w.is_finite())
    }

    /// New pane after the focused one, showing `route` (queued session request included), and focused.
    /// A session request goes to the Sessions page already shown in a pane (focused) instead of a new pane.
    pub fn open(&mut self, dir: Dir, route: Route, session: Option<SessionRequest>, nav: &mut Nav) {
        if session.is_some() && route == Route::Sessions {
            let shown = self.panes.iter().find_map(|(id, p)| {
                (*id != self.focus && self.slots[&p.slot()].nav.route == Route::Sessions)
                    .then_some(*id)
            });
            if nav.route == Route::Sessions || shown.is_some() {
                if let Some(id) = shown.filter(|_| nav.route != Route::Sessions) {
                    self.focus(id, nav);
                }
                nav.pending_session = session;
                return;
            }
        }
        let dir = split_dir(dir, self.focused_width());
        let id = self.next;
        self.next += 1;
        if !self.tree.split(self.focus, dir, id) {
            return;
        }
        let mut sl = slot();
        sl.nav.go(route);
        sl.nav.pending_session = session;
        self.slots.insert(id, sl);
        self.panes.insert(id, Pane::single(id));
        self.maximized = false;
        self.focus(id, nav);
    }

    pub fn close(&mut self, nav: &mut Nav) {
        self.close_pane(self.focus, nav);
    }

    pub fn run(&mut self, cmd: PaneCmd, nav: &mut Nav) {
        match cmd {
            PaneCmd::Split(d) => {
                let r = nav.route.clone();
                self.open(d, r, None, nav)
            }
            PaneCmd::Close => self.close(nav),
            PaneCmd::Maximize => self.maximized = !self.maximized,
            PaneCmd::NewTab => self.new_tab(self.focus, nav),
            PaneCmd::NextTab => self.cycle(1, nav),
            PaneCmd::PrevTab => self.cycle(-1, nav),
            PaneCmd::Focus(s) => {
                let mut rects = Vec::new();
                self.tree.rects(self.root, &mut rects);
                if let Some(i) = neighbour(&rects, self.focus, s) {
                    self.maximized = false;
                    self.focus(i, nav);
                }
            }
        }
    }

    pub fn show(&mut self, ui: &mut Ui, cx: &mut Cx) {
        let root = ui.available_rect_before_wrap();
        self.root = root;
        let maximized = self.maximized;
        let Panes {
            tree,
            focus,
            panes,
            slots,
            drag,
            ..
        } = self;
        let mut v = View {
            sole: panes.len() == 1,
            maximized,
            panes,
            slots,
            focus: *focus,
            drag,
            acts: Vec::new(),
            hover: None,
        };
        if maximized {
            leaf(*focus, root, ui, cx, &mut v);
        } else {
            draw(tree, root, ui, cx, &mut v);
        }
        ui.advance_cursor_after_rect(root);
        if let Some((from, slot)) = *v.drag {
            let (released, down) = ui.input(|i| (i.pointer.any_released(), i.pointer.any_down()));
            if released || !down {
                *v.drag = None;
                if let (true, Some((to, z))) = (released, v.hover) {
                    v.acts.push(Act::Move(from, slot, to, z));
                }
            } else {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            }
        }
        let acts = v.acts;
        for a in acts {
            match a {
                Act::Focus(i) => self.focus(i, cx.nav),
                Act::Activate(p, i) => self.activate(p, i, cx.nav),
                Act::CloseTab(p, i) => self.close_tab(p, i, cx.nav),
                Act::NewTab(p) => self.new_tab(p, cx.nav),
                Act::ClosePane(p) => self.close_pane(p, cx.nav),
                Act::Maximize(p) => {
                    self.focus(p, cx.nav);
                    self.maximized = !self.maximized;
                }
                Act::Move(f, s, t, z) => self.move_tab(f, s, t, z, cx.nav),
            }
        }
    }
}

/// Deferred pane changes collected while drawing.
enum Act {
    Focus(u32),
    Activate(u32, usize),
    CloseTab(u32, usize),
    NewTab(u32),
    ClosePane(u32),
    Maximize(u32),
    Move(u32, u32, u32, Zone),
}

struct View<'a> {
    panes: &'a HashMap<u32, Pane>,
    slots: &'a mut HashMap<u32, Slot>,
    focus: u32,
    sole: bool,
    maximized: bool,
    drag: &'a mut Option<(u32, u32)>,
    acts: Vec<Act>,
    /// Pane and zone under the pointer while a tab is dragged.
    hover: Option<(u32, Zone)>,
}

const HEAD: f32 = 30.0;
const TAB_MAX_W: f32 = 170.0;
const TAB_MIN_W: f32 = 70.0;

fn head_button(ui: &mut Ui, text: &str, tip: &str) -> bool {
    ui.add(
        egui::Button::new(egui::RichText::new(text).size(16.0))
            .frame(false)
            .min_size(vec2(28.0, 24.0)),
    )
    .on_hover_text(tip)
    .clicked()
}

/// Pane header: tabs on the left; new tab, maximize and close on the right.
fn header(id: u32, head: Rect, ui: &mut Ui, cx: &Cx, v: &mut View) {
    let t = theme::get();
    let focused = id == v.focus;
    let pane = &v.panes[&id];
    ui.painter().rect_filled(
        head,
        0.0,
        if focused {
            t.accent.gamma_multiply(0.14)
        } else {
            t.panel
        },
    );
    let mut btns = ui.new_child(
        UiBuilder::new()
            .max_rect(head.shrink2(vec2(4.0, 2.0)))
            .id_salt(("head-btns", id))
            .layout(egui::Layout::right_to_left(egui::Align::Center)),
    );
    if !v.sole && head_button(&mut btns, "\u{2715}", "Fermer le volet (Ctrl+Maj+W)") {
        v.acts.push(Act::ClosePane(id));
    }
    let (icon, tip) = if v.maximized {
        ("\u{25a3}", "Restaurer (Ctrl+Maj+M)")
    } else {
        ("\u{25a1}", "Agrandir le volet (Ctrl+Maj+M)")
    };
    if head_button(&mut btns, icon, tip) {
        v.acts.push(Act::Maximize(id));
    }
    if head_button(&mut btns, "+", "Nouvel onglet (Ctrl+Maj+T)") {
        v.acts.push(Act::NewTab(id));
    }
    let mut bar = Rect::from_min_max(head.min, pos2(btns.min_rect().left() - 4.0, head.bottom()));
    let font = egui::FontId::proportional(theme::SIZE_BODY);
    let titles: Vec<String> = pane
        .tabs
        .iter()
        .enumerate()
        .map(|(i, s)| {
            if focused && i == pane.active {
                &cx.nav.route
            } else {
                &v.slots[s].nav.route
            }
            .title()
        })
        .collect();
    let natural: Vec<f32> = titles
        .iter()
        .map(|title| {
            let tw = ui
                .painter()
                .layout_no_wrap(title.clone(), font.clone(), theme::get().ink)
                .size()
                .x;
            (tw + 14.0 + 22.0).min(TAB_MAX_W)
        })
        .collect();
    let n = titles.len();
    let (mut first, mut shown) = (0, n);
    if n as f32 * (TAB_MIN_W + 2.0) > bar.width() - 4.0 {
        // Even the minimum width does not fit: keep the active tab visible, the menu lists them all.
        bar.max.x -= 28.0;
        shown = (((bar.width() - 4.0) / (TAB_MIN_W + 2.0)) as usize).clamp(1, n);
        first = (pane.active + 1).saturating_sub(shown);
        let menu = Rect::from_min_size(
            pos2(bar.right() + 2.0, head.top() + 3.0),
            vec2(26.0, HEAD - 3.0),
        );
        let mut m = ui.new_child(UiBuilder::new().max_rect(menu).id_salt(("tab-menu", id)));
        m.menu_button("\u{25be}", |ui| {
            for (i, t) in titles.iter().enumerate() {
                if ui.selectable_label(i == pane.active, t).clicked() {
                    v.acts.push(Act::Activate(id, i));
                    ui.close_menu();
                }
            }
        });
    }
    // Shrink evenly (never below the minimum) when the natural widths overflow.
    let cap = ((bar.width() - 4.0) / shown as f32 - 2.0).clamp(TAB_MIN_W, TAB_MAX_W);
    let mut x = bar.left() + 4.0;
    for i in first..first + shown {
        let s = &pane.tabs[i];
        let active = i == pane.active;
        let title = titles[i].clone();
        let w = natural[i].min(cap);
        let r = Rect::from_min_size(pos2(x, head.top() + 3.0), vec2(w, HEAD - 3.0));
        x += w + 2.0;
        let resp = ui
            .interact(r, ui.id().with(("tab", id, *s)), Sense::click_and_drag())
            .on_hover_text(&title);
        let cross = Rect::from_min_size(pos2(r.right() - 22.0, r.top()), vec2(22.0, r.height()));
        let cresp = ui.interact(cross, ui.id().with(("tabx", id, *s)), Sense::click());
        let bg = if active {
            t.canvas
        } else if resp.hovered() {
            t.raised
        } else {
            t.panel
        };
        ui.painter().rect_filled(r, 4.0, bg);
        let clip = Rect::from_min_max(r.min, pos2(cross.left(), r.bottom()));
        let col = if active { t.ink } else { t.ink_muted };
        let mut job = egui::text::LayoutJob::simple_singleline(title, font.clone(), col);
        job.wrap = egui::text::TextWrapping::truncate_at_width((clip.width() - 12.0).max(0.0));
        let g = ui.painter().layout_job(job);
        ui.painter().with_clip_rect(clip).galley(
            pos2(r.left() + 8.0, r.center().y - g.size().y / 2.0),
            g,
            col,
        );
        ui.painter().text(
            cross.center(),
            egui::Align2::CENTER_CENTER,
            "\u{2715}",
            egui::FontId::proportional(theme::SIZE_BODY),
            if cresp.hovered() {
                t.failure
            } else {
                t.ink_faint
            },
        );
        if cresp.clicked() || resp.middle_clicked() {
            v.acts.push(Act::CloseTab(id, i));
        } else if resp.clicked() {
            v.acts.push(Act::Activate(id, i));
        }
        if resp.drag_started_by(egui::PointerButton::Primary) {
            *v.drag = Some((id, *s));
        }
    }
}

fn leaf(id: u32, rect: Rect, ui: &mut Ui, cx: &mut Cx, v: &mut View) {
    let t = theme::get();
    let Some(pane) = v.panes.get(&id) else {
        return;
    };
    let focused = id == v.focus;
    let head = Rect::from_min_size(rect.min, vec2(rect.width(), HEAD));
    let body = Rect::from_min_max(pos2(rect.left(), head.bottom()), rect.max);
    let slot_id = pane.slot();
    let ntabs = pane.tabs.len();
    header(id, head, ui, cx, v);
    let Some(sl) = v.slots.get_mut(&slot_id) else {
        return;
    };
    let margin = theme::PAGE_MARGIN as f32;
    let inner = body.shrink2(vec2(margin, theme::PAD));
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(inner)
            .id_salt(("pane", id, slot_id))
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    child.set_clip_rect(body.intersect(ui.clip_rect()));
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
    if focused && !v.sole {
        ui.painter().rect_stroke(
            rect.shrink(1.0),
            0.0,
            egui::Stroke::new(2.0, t.accent.gamma_multiply(0.85)),
            egui::StrokeKind::Inside,
        );
    }
    let ptr = ui.input(|i| i.pointer.interact_pos());
    if ui.input(|i| i.pointer.any_pressed())
        && ptr.is_some_and(|p| rect.contains(p) && ui.clip_rect().contains(p))
    {
        v.acts.push(Act::Focus(id));
    }
    if let (Some((from, _)), Some(p)) = (*v.drag, ui.input(|i| i.pointer.latest_pos())) {
        if rect.contains(p) {
            let z = zone(rect, p);
            // Dropping on the centre of its own pane, or splitting a single-tab pane from itself, does nothing.
            if from != id || (z != Zone::Center && ntabs > 1) {
                v.hover = Some((id, z));
                let hl = match z {
                    Zone::Center => rect.shrink(6.0),
                    Zone::Edge(Side::Left) => rect.split_left_right_at_fraction(0.5).0,
                    Zone::Edge(Side::Right) => rect.split_left_right_at_fraction(0.5).1,
                    Zone::Edge(Side::Up) => rect.split_top_bottom_at_fraction(0.5).0,
                    Zone::Edge(Side::Down) => rect.split_top_bottom_at_fraction(0.5).1,
                };
                ui.painter()
                    .rect_filled(hl, 4.0, t.accent.gamma_multiply(0.25));
                ui.painter().rect_stroke(
                    hl,
                    4.0,
                    egui::Stroke::new(2.0, t.accent),
                    egui::StrokeKind::Inside,
                );
            }
        }
    }
}

fn draw(node: &mut Node, rect: Rect, ui: &mut Ui, cx: &mut Cx, v: &mut View) {
    let t = theme::get();
    match node {
        Node::Leaf(id) => leaf(*id, rect, ui, cx, v),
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
                    if len > 0.0 {
                        let min = (MIN_PANE_PX / len).clamp(MIN_RATIO, 0.5);
                        *ratio = ((pos - lo) / len).clamp(min, 1.0 - min);
                    }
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
            draw(a, ra, ui, cx, v);
            draw(b, rb, ui, cx, v);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn narrow_root_stacks() {
        assert_eq!(split_dir(Dir::Right, Some(700.0)), Dir::Down);
        assert_eq!(split_dir(Dir::Right, Some(800.0)), Dir::Right);
        assert_eq!(split_dir(Dir::Right, None), Dir::Right);
    }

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
        p.open(Dir::Down, Route::Sessions, None, &mut nav);
        assert_eq!(
            (p.len(), p.focus, nav.route.clone()),
            (3, 2, Route::Sessions)
        );
        let s = p.snapshot(&nav);
        let mut nav2 = Nav::default();
        let q = Panes::restore(Some(&s), &mut nav2);
        assert_eq!((q.len(), q.focus, nav2.route), (3, 2, Route::Sessions));
        // A layout saved while the Terminal page existed opens Sessions.
        let old = s.replace("\"Sessions\"", "\"Terminal\"");
        let mut nav5 = Nav::default();
        assert_eq!(Panes::restore(Some(&old), &mut nav5).len(), 3);
        assert_eq!(nav5.route, Route::Sessions);
        assert_eq!(q.slots[&1].nav.route, Route::Issue("GH-1".into()));
        assert_eq!(q.slots[&0].nav.route, Route::Board);
        let bad = s
            .replace("\"Sessions\"", "\"Nope\"")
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
    fn session_request_reuses_the_sessions_pane() {
        let req = || Some(SessionRequest::Shell { input: None });
        let mut nav = Nav::default();
        nav.go(Route::Board);
        let mut p = Panes::restore(None, &mut nav);
        p.open(Dir::Right, Route::Sessions, req(), &mut nav);
        assert_eq!((p.len(), p.focus), (2, 1));
        assert!(nav.pending_session.take().is_some());
        p.focus(0, &mut nav);
        p.open(Dir::Right, Route::Sessions, req(), &mut nav);
        assert_eq!(
            (p.len(), p.focus, nav.route.clone()),
            (2, 1, Route::Sessions)
        );
        assert!(nav.pending_session.is_some());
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

    fn two() -> (Panes, Nav) {
        let mut nav = Nav::default();
        nav.go(Route::Board);
        let mut p = Panes::restore(None, &mut nav);
        p.open(Dir::Right, Route::Inbox, None, &mut nav);
        (p, nav)
    }

    fn tabs(p: &Panes, id: u32) -> (Vec<u32>, usize) {
        (p.panes[&id].tabs.clone(), p.panes[&id].active)
    }

    #[test]
    fn tab_add_activate_close() {
        let (mut p, mut nav) = two();
        p.new_tab(1, &mut nav);
        assert_eq!((tabs(&p, 1), p.focus), ((vec![1, 2], 1), 1));
        assert_eq!(
            nav.route,
            Nav::default().route,
            "new tab shows the default page"
        );
        p.activate(1, 0, &mut nav);
        assert_eq!(nav.route, Route::Inbox, "first tab nav back");
        p.run(PaneCmd::NextTab, &mut nav);
        assert_eq!(tabs(&p, 1).1, 1);
        p.run(PaneCmd::NextTab, &mut nav);
        assert_eq!(tabs(&p, 1).1, 0, "wraps");
        p.close_tab(1, 0, &mut nav);
        assert_eq!(tabs(&p, 1), (vec![2], 0));
        assert!(!p.slots.contains_key(&1));
        p.close_tab(1, 0, &mut nav);
        assert_eq!(
            (p.len(), p.focus, nav.route.clone()),
            (1, 0, Route::Board),
            "last tab closes the pane"
        );
        p.close_tab(0, 0, &mut nav);
        assert_eq!(p.len(), 1, "last pane stays");
    }

    #[test]
    fn move_tab_between_panes_and_dock() {
        let (mut p, mut nav) = two();
        p.new_tab(1, &mut nav);
        p.move_tab(1, 1, 0, Zone::Center, &mut nav);
        assert_eq!(
            (tabs(&p, 0), tabs(&p, 1), p.focus),
            ((vec![0, 1], 1), (vec![2], 0), 0)
        );
        assert_eq!(nav.route, Route::Inbox, "moved tab keeps its nav");
        assert!(p.slots.contains_key(&1));
        p.move_tab(0, 1, 0, Zone::Edge(Side::Left), &mut nav);
        let mut ids = Vec::new();
        p.tree.leaves(&mut ids);
        assert_eq!(ids, [3, 0, 1], "new pane on the left of pane 0");
        assert_eq!((tabs(&p, 3), tabs(&p, 0)), ((vec![1], 0), (vec![0], 0)));
        p.move_tab(0, 0, 0, Zone::Edge(Side::Up), &mut nav);
        assert_eq!(p.len(), 3, "single tab cannot split its own pane");
        p.move_tab(1, 2, 3, Zone::Edge(Side::Down), &mut nav);
        assert_eq!(
            (p.len(), p.panes.contains_key(&1)),
            (3, false),
            "emptied source pane closes"
        );
        assert_eq!(p.focus, 4);
    }

    #[test]
    fn maximize_keeps_tree() {
        let (mut p, mut nav) = two();
        let before = p.tree.clone();
        p.run(PaneCmd::Maximize, &mut nav);
        assert!(p.maximized);
        p.run(PaneCmd::Maximize, &mut nav);
        assert!(!p.maximized);
        assert_eq!(p.tree, before);
    }

    #[test]
    fn layout_changes_leave_maximized() {
        let (mut p, mut nav) = two();
        p.root = area();
        p.focus(1, &mut nav);
        for cmd in [PaneCmd::Split(Dir::Right), PaneCmd::Focus(Side::Left)] {
            p.maximized = true;
            p.run(cmd, &mut nav);
            assert!(!p.maximized);
        }
        p.maximized = true;
        let (f, s) = (p.focus, p.panes[&p.focus].tabs[0]);
        let other = *p.panes.keys().find(|k| **k != f).unwrap();
        p.move_tab(f, s, other, Zone::Center, &mut nav);
        assert!(!p.maximized);
    }

    #[test]
    fn zones() {
        let r = area();
        assert_eq!(zone(r, pos2(500.0, 300.0)), Zone::Center);
        assert_eq!(zone(r, pos2(10.0, 300.0)), Zone::Edge(Side::Left));
        assert_eq!(zone(r, pos2(990.0, 300.0)), Zone::Edge(Side::Right));
        assert_eq!(zone(r, pos2(500.0, 5.0)), Zone::Edge(Side::Up));
        assert_eq!(zone(r, pos2(500.0, 595.0)), Zone::Edge(Side::Down));
    }

    #[test]
    fn tabs_saved_and_old_layout_loads() {
        let (mut p, mut nav) = two();
        p.new_tab(1, &mut nav);
        p.move_tab(0, 0, 1, Zone::Center, &mut nav);
        let s = p.snapshot(&nav);
        let mut nav2 = Nav::default();
        let q = Panes::restore(Some(&s), &mut nav2);
        assert_eq!((q.len(), q.focus, tabs(&q, 1)), (1, 1, (vec![1, 2, 0], 2)));
        assert_eq!(nav2.route, Route::Board);
        assert_eq!(q.slots[&1].nav.route, Route::Inbox);
        let old = format!(
            r#"{{"tree":{{"Split":{{"dir":"Right","ratio":0.4,"a":{{"Leaf":0}},"b":{{"Leaf":1}}}}}},"focus":1,"routes":[[0,"{}"],[1,"{}"]]}}"#,
            Route::Board.to_pref(),
            Route::Inbox.to_pref()
        );
        let mut nav3 = Nav::default();
        let o = Panes::restore(Some(&old), &mut nav3);
        assert_eq!(
            (o.len(), o.focus, tabs(&o, 0), tabs(&o, 1)),
            (2, 1, (vec![0], 0), (vec![1], 0))
        );
        assert_eq!(
            (o.next, nav3.route, o.slots[&0].nav.route.clone()),
            (2, Route::Inbox, Route::Board)
        );
    }
}
