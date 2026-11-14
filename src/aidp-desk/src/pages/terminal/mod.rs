//! Page « Terminal »: Claude Code sessions in embedded PTYs (tabs, 1 / 2 / 2x2 split), sessions panel on the left.
//! Terminals stay alive across page switches; only the visible ones are drawn.
mod pty;
mod sessions;

use crate::api::keys;
use crate::api::types::{List, Project};
use crate::cx::Cx;
use crate::nav::{Route, TermRequest};
use crate::theme;
use crate::ui::{self, Tone};
use egui::{Rect, RichText, Vec2};
use pty::Pty;
use serde::{Deserialize, Serialize};
use sessions::{DSession, Transcript, Worktree};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    #[default]
    Claude,
    Shell,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Layout {
    #[default]
    One,
    Two,
    Grid,
}

impl Layout {
    fn id(self) -> &'static str {
        match self {
            Layout::One => "one",
            Layout::Two => "two",
            Layout::Grid => "grid",
        }
    }
    fn n(self) -> usize {
        match self {
            Layout::One => 1,
            Layout::Two => 2,
            Layout::Grid => 4,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct SavedTab {
    pub cwd: String,
    pub kind: Kind,
    pub title: String,
    pub claude_session_id: Option<String>,
}

/// Terminal settings (kept in `cx.prefs()`, keys `terminal/*`) + open terminals (`aidp-desk-terminal.json`
/// next to the desk config: a list that can exceed the prefs value limit).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Saved {
    #[serde(skip)]
    pub layout: Layout,
    /// Lines of scrollback per terminal.
    #[serde(skip)]
    pub scrollback: usize,
    /// Command of a Claude session (PowerShell syntax; quote a path with spaces).
    #[serde(skip)]
    pub claude_cmd: String,
    /// Extra args appended after the command.
    #[serde(skip)]
    pub claude_args: String,
    pub open: Vec<SavedTab>,
}

impl Default for Saved {
    fn default() -> Self {
        Saved {
            layout: Layout::One,
            scrollback: 5000,
            claude_cmd: "claude".into(),
            claude_args: String::new(),
            open: Vec::new(),
        }
    }
}

/// Open terminals of pane `slot` (the first pane keeps the historical file name).
fn file(slot: u32) -> String {
    match slot {
        0 => "aidp-desk-terminal.json".into(),
        n => format!("aidp-desk-terminal-{n}.json"),
    }
}

/// A closed pane forgets its saved terminals.
pub fn forget_slot(slot: u32) {
    if slot != 0 {
        let _ = std::fs::remove_file(crate::config::sibling(&file(slot)));
    }
}

impl Saved {
    fn load(slot: u32) -> Self {
        std::fs::read_to_string(crate::config::sibling(&file(slot)))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }
    fn save(&self, slot: u32) {
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(crate::config::sibling(&file(slot)), s);
        }
    }
}

struct Tab {
    id: u64,
    saved: SavedTab,
    pty: Option<Pty>,
    err: Option<String>,
}

impl Tab {
    fn alive(&self) -> bool {
        self.pty
            .as_ref()
            .is_some_and(|p| p.meta.lock().is_ok_and(|m| m.exit.is_none() && !m.dead))
    }
    fn exit(&self) -> Option<i32> {
        self.pty
            .as_ref()
            .and_then(|p| p.meta.lock().ok().and_then(|m| m.exit))
    }
    fn dead(&self) -> bool {
        self.pty.is_none()
            || self
                .pty
                .as_ref()
                .is_some_and(|p| p.meta.lock().is_ok_and(|m| m.dead || m.exit.is_some()))
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Src {
    Daemon,
    Local,
    Trees,
}

/// `powershell -Command` line for a Claude session (the id is validated: it ends up in a command line).
fn claude_line(cfg: &Saved, resume: Option<&str>) -> String {
    let mut l = format!("& {} {}", cfg.claude_cmd, cfg.claude_args);
    if let Some(id) =
        resume.filter(|i| !i.is_empty() && i.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
    {
        l.push_str(&format!(" --resume {id}"));
    }
    l
}

pub struct TerminalPage {
    slot: u32,
    /// Settings last written to the prefs (several terminal panes must not overwrite each other every frame).
    synced: Option<(Layout, usize, String, String)>,
    cfg: Saved,
    tabs: Vec<Tab>,
    next: u64,
    active: u64,
    grab: bool,
    dirty: bool,
    offer: bool,
    inited: bool,
    side: bool,
    src: Src,
    q: String,
    status: String,
    project: Option<String>,
    rename: Option<(u64, String)>,
    confirm_close: Option<u64>,
    settings: bool,
}

impl TerminalPage {
    pub fn new(slot: u32) -> Self {
        TerminalPage {
            slot,
            synced: None,
            cfg: Saved::default(),
            tabs: Vec::new(),
            next: 1,
            active: 0,
            grab: false,
            dirty: false,
            offer: false,
            inited: false,
            side: true,
            src: Src::Daemon,
            q: String::new(),
            status: String::new(),
            project: None,
            rename: None,
            confirm_close: None,
            settings: false,
        }
    }
}

impl Default for TerminalPage {
    fn default() -> Self {
        Self::new(0)
    }
}

impl TerminalPage {
    pub fn open_new(&mut self, ctx: &egui::Context, cwd: &str, title: &str) {
        self.open(
            ctx,
            SavedTab {
                cwd: cwd.into(),
                kind: Kind::Claude,
                title: title.into(),
                claude_session_id: None,
            },
        );
    }

    pub fn open_resume(
        &mut self,
        ctx: &egui::Context,
        cwd: &str,
        claude_session_id: &str,
        title: &str,
    ) {
        self.open(
            ctx,
            SavedTab {
                cwd: cwd.into(),
                kind: Kind::Claude,
                title: title.into(),
                claude_session_id: Some(claude_session_id.into()),
            },
        );
    }

    pub fn open_shell(&mut self, ctx: &egui::Context, cwd: &str) {
        self.open(
            ctx,
            SavedTab {
                cwd: cwd.into(),
                kind: Kind::Shell,
                title: "Shell".into(),
                claude_session_id: None,
            },
        );
    }

    fn open(&mut self, ctx: &egui::Context, saved: SavedTab) {
        let mut t = Tab {
            id: self.next,
            saved,
            pty: None,
            err: None,
        };
        self.next += 1;
        self.spawn(ctx, &mut t);
        self.active = t.id;
        self.grab = true;
        self.dirty = true;
        self.tabs.push(t);
    }

    fn spawn(&self, ctx: &egui::Context, t: &mut Tab) {
        let args = match t.saved.kind {
            Kind::Shell => vec!["-NoLogo".to_string()],
            Kind::Claude => vec![
                "-NoLogo".into(),
                "-Command".into(),
                claude_line(&self.cfg, t.saved.claude_session_id.as_deref()),
            ],
        };
        match Pty::spawn(
            ctx,
            &t.saved.cwd,
            "powershell.exe".into(),
            args,
            self.cfg.scrollback,
        ) {
            Ok(p) => (t.pty, t.err) = (Some(p), None),
            Err(e) => (t.pty, t.err) = (None, Some(e.to_string())),
        }
    }

    fn close(&mut self, id: u64) {
        self.tabs.retain(|t| t.id != id);
        if self.active == id {
            self.active = self.tabs.last().map_or(0, |t| t.id);
            self.grab = true;
        }
        self.dirty = true;
    }

    fn layout_key(&self) -> String {
        match self.slot {
            0 => "terminal/layout".into(),
            n => format!("terminal/layout.{n}"),
        }
    }

    /// Settings live in `cx.prefs()`, written once per change.
    fn sync_prefs(&mut self, cx: &mut Cx) {
        let now = (
            self.cfg.layout,
            self.cfg.scrollback,
            self.cfg.claude_cmd.clone(),
            self.cfg.claude_args.clone(),
        );
        if self.synced.as_ref() == Some(&now) {
            return;
        }
        let p = cx.prefs();
        p.set(&self.layout_key(), self.cfg.layout.id());
        p.set("terminal/scrollback", &now.1.to_string());
        p.set("terminal/claudeCmd", &now.2);
        p.set("terminal/claudeArgs", &now.3);
        self.synced = Some(now);
    }

    fn init(&mut self, cx: &mut Cx) {
        if !self.inited {
            self.inited = true;
            self.cfg = Saved::load(self.slot);
            let layout_key = self.layout_key();
            let p = cx.prefs();
            self.cfg.layout = match p.get(&layout_key) {
                Some("two") => Layout::Two,
                Some("grid") => Layout::Grid,
                _ => Layout::One,
            };
            if let Some(n) = p.parse::<usize>("terminal/scrollback") {
                self.cfg.scrollback = n.clamp(100, 100_000);
            }
            if let Some(c) = p.get("terminal/claudeCmd") {
                self.cfg.claude_cmd = c.into();
            }
            if let Some(a) = p.get("terminal/claudeArgs") {
                self.cfg.claude_args = a.into();
            }
            self.offer = !self.cfg.open.is_empty();
            let cwd = self.default_cwd(cx);
            for _ in 0..crate::shots::Shots::terms() {
                self.open_shell(cx.ctx, &cwd);
            }
        }
        if let Some(r) = cx.nav.pending_terminal.take() {
            match r {
                TermRequest::Shell { input } => {
                    let cwd = self.default_cwd(cx);
                    self.open_shell(cx.ctx, &cwd);
                    if let (Some(i), Some(p)) =
                        (input, self.tabs.last().and_then(|t| t.pty.as_ref()))
                    {
                        p.write(i.into_bytes());
                    }
                }
                TermRequest::Resume { cwd, id, title } => {
                    self.open_resume(cx.ctx, &cwd, &id, &title)
                }
                TermRequest::Claude { cwd, title } => self.open_new(cx.ctx, &cwd, &title),
            }
        }
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        self.init(cx);
        self.sync_prefs(cx);
        self.toolbar(ui);
        if self.offer {
            ui::card(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(format!(
                        "{} terminal(aux) de la dernière session.",
                        self.cfg.open.len()
                    ));
                    if ui.button("Rouvrir").clicked() {
                        for s in std::mem::take(&mut self.cfg.open) {
                            self.open(cx.ctx, s);
                        }
                        self.offer = false;
                    }
                    if ui.button("Ignorer").clicked() {
                        self.cfg.open.clear();
                        self.offer = false;
                        self.dirty = true;
                    }
                });
            });
        }
        if self.side {
            egui::SidePanel::left(ui.id().with("term_side"))
                .resizable(true)
                .default_width(300.0)
                .frame(egui::Frame::new())
                .show_inside(ui, |ui| self.panel(ui, cx));
        }
        self.tab_strip(ui, cx);
        self.panes(ui, cx);
        self.confirm(cx);
        if self.dirty {
            self.cfg.open = self.tabs.iter().map(|t| t.saved.clone()).collect();
            self.cfg.save(self.slot);
            self.dirty = false;
        }
    }

    fn toolbar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.toggle_value(&mut self.side, "Sessions");
            for (l, label) in [
                (Layout::One, "1"),
                (Layout::Two, "2 côte à côte"),
                (Layout::Grid, "2×2"),
            ] {
                if ui.selectable_label(self.cfg.layout == l, label).clicked() {
                    self.cfg.layout = l;
                    self.dirty = true;
                }
            }
            ui.toggle_value(&mut self.settings, "Réglages");
        });
        if self.settings {
            ui.horizontal(|ui| {
                ui.label("Commande Claude");
                ui.add(egui::TextEdit::singleline(&mut self.cfg.claude_cmd).desired_width(160.0));
                ui.label("Arguments");
                ui.add(egui::TextEdit::singleline(&mut self.cfg.claude_args).desired_width(200.0));
                ui.label("Historique (lignes)");
                ui.add(egui::DragValue::new(&mut self.cfg.scrollback).range(100..=100_000));
            });
            ui::muted(ui, "L'historique s'applique aux nouveaux terminaux.");
        }
    }

    fn default_cwd(&self, cx: &mut Cx) -> String {
        let pid = self.project.clone().or_else(|| cx.project.clone());
        let projects = cx.get::<List<Project>>(keys::PROJECTS, "/projects");
        projects
            .data
            .as_deref()
            .and_then(|l| l.0.iter().find(|p| Some(&p.id) == pid.as_ref()))
            .map_or_else(|| ".".into(), |p| p.path.clone())
    }

    fn tab_strip(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        let th = theme::get();
        let cwd = self.default_cwd(cx);
        let mut close = None;
        let mut rename_done = None;
        let mut open = false;
        egui::ScrollArea::horizontal()
            .id_salt("term_tabs")
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    for t in &self.tabs {
                        let tone = match (t.alive(), t.exit()) {
                            (true, _) => Tone::Ok,
                            (_, Some(0)) => Tone::Muted,
                            _ => Tone::Danger,
                        };
                        if let Some((id, buf)) = self.rename.as_mut().filter(|(id, _)| *id == t.id)
                        {
                            let r = ui.add(egui::TextEdit::singleline(buf).desired_width(120.0));
                            r.request_focus();
                            if r.lost_focus() {
                                if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                    rename_done = Some((*id, buf.clone()));
                                } else {
                                    rename_done = Some((*id, String::new()));
                                }
                            }
                            continue;
                        }
                        let selected = self.active == t.id;
                        let font = egui::FontId::proportional(theme::SIZE_BODY);
                        let tw = ui
                            .painter()
                            .layout_no_wrap(t.saved.title.clone(), font.clone(), th.ink)
                            .size()
                            .x;
                        let (rect, r) = ui
                            .allocate_exact_size(egui::vec2(tw + 56.0, 30.0), egui::Sense::click());
                        let fill = if selected {
                            th.canvas
                        } else if r.hovered() {
                            th.raised
                        } else {
                            egui::Color32::TRANSPARENT
                        };
                        let top = egui::CornerRadius {
                            nw: theme::RADIUS_BTN,
                            ne: theme::RADIUS_BTN,
                            sw: 0,
                            se: 0,
                        };
                        ui.painter().rect_filled(rect, top, fill);
                        let cy = rect.center().y;
                        ui.painter().circle_filled(
                            egui::pos2(rect.left() + 12.0, cy),
                            3.0,
                            tone.color(),
                        );
                        ui.painter().text(
                            egui::pos2(rect.left() + 22.0, cy),
                            egui::Align2::LEFT_CENTER,
                            &t.saved.title,
                            font,
                            if selected { th.ink } else { th.ink_muted },
                        );
                        let xr = egui::Rect::from_center_size(
                            egui::pos2(rect.right() - 14.0, cy),
                            egui::vec2(18.0, 18.0),
                        );
                        let show_x = selected || r.hovered();
                        let xresp =
                            ui.interact(xr, ui.id().with(("tab_x", t.id)), egui::Sense::click());
                        if show_x {
                            if xresp.hovered() {
                                ui.painter().rect_filled(xr, 4.0, th.selected);
                            }
                            ui.painter().text(
                                xr.center(),
                                egui::Align2::CENTER_CENTER,
                                "\u{00d7}",
                                egui::FontId::proportional(14.0),
                                if xresp.hovered() {
                                    th.ink
                                } else {
                                    th.ink_muted
                                },
                            );
                        }
                        if xresp.clicked() {
                            close = Some(t.id);
                        } else if r.clicked() {
                            self.active = t.id;
                            self.grab = true;
                        }
                        if r.double_clicked() {
                            self.rename = Some((t.id, t.saved.title.clone()));
                        }
                        r.on_hover_text(format!("{}\nDouble-clic : renommer", t.saved.cwd));
                    }
                    if ui::ghost_button(ui, "+")
                        .on_hover_text("Nouveau shell")
                        .clicked()
                    {
                        open = true;
                    }
                });
            });
        if open {
            self.open_shell(cx.ctx, &cwd);
        }
        if let Some((id, name)) = rename_done {
            self.rename = None;
            if let (false, Some(t)) = (
                name.trim().is_empty(),
                self.tabs.iter_mut().find(|t| t.id == id),
            ) {
                t.saved.title = name.trim().into();
                self.dirty = true;
            }
        }
        if let Some(id) = close {
            if self.tabs.iter().any(|t| t.id == id && t.alive()) {
                self.confirm_close = Some(id);
            } else {
                self.close(id);
            }
        }
    }

    fn confirm(&mut self, cx: &mut Cx) {
        let Some(id) = self.confirm_close else { return };
        let mut answer = None;
        let esc = ui::modal(cx.ctx, "term_close", "Fermer le terminal ?", |ui| {
            ui.label("Le processus est encore actif : il sera arrêté.");
            ui.horizontal(|ui| {
                if ui.button("Fermer").clicked() {
                    answer = Some(true);
                }
                if ui.button("Annuler").clicked() {
                    answer = Some(false);
                }
            });
        });
        if answer == Some(true) {
            self.close(id);
        }
        if answer.is_some() || esc {
            self.confirm_close = None;
        }
    }

    fn panes(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        let full = ui.available_rect_before_wrap();
        if self.tabs.is_empty() {
            ui.allocate_rect(full, egui::Sense::hover());
            ui.vertical_centered(|ui| {
                ui.add_space(40.0);
                ui::muted(ui, "Aucun terminal. Ouvrez une session depuis le panneau « Sessions » ou « + Shell ».");
            });
            return;
        }
        ui.allocate_rect(full, egui::Sense::hover());
        let n = self.cfg.layout.n();
        let idx = self
            .tabs
            .iter()
            .position(|t| t.id == self.active)
            .unwrap_or(0);
        let first = idx / n * n;
        let (cols, rows) = match n {
            1 => (1, 1),
            2 => (2, 1),
            _ => (2, 2),
        };
        let gap = 6.0;
        let cell = Vec2::new(
            (full.width() - gap * (cols - 1) as f32) / cols as f32,
            (full.height() - gap * (rows - 1) as f32) / rows as f32,
        );
        let mut act = None;
        let mut restart = None;
        for k in 0..n.min(self.tabs.len() - first) {
            let rect = Rect::from_min_size(
                full.min
                    + Vec2::new(
                        (k % cols) as f32 * (cell.x + gap),
                        (k / cols) as f32 * (cell.y + gap),
                    ),
                cell,
            );
            let t = &mut self.tabs[first + k];
            let focused = t.id == self.active;
            let mut body = rect;
            if t.dead() {
                let bar = Rect::from_min_size(rect.min, Vec2::new(rect.width(), 26.0));
                body.min.y += 26.0;
                let mut b = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(bar)
                        .layout(egui::Layout::left_to_right(egui::Align::Center)),
                );
                match (&t.err, t.exit()) {
                    (Some(e), _) => {
                        b.colored_label(Tone::Danger.color(), format!("Échec du lancement : {e}"));
                    }
                    (_, Some(c)) => {
                        let tone = if c == 0 { Tone::Muted } else { Tone::Danger };
                        b.label("Terminé, ");
                        if b.link(RichText::new(format!("code {c}")).color(tone.color()))
                            .on_hover_text("Copier")
                            .clicked()
                        {
                            cx.ctx.copy_text(format!("code {c}"));
                        }
                    }
                    _ => {
                        b.label("Terminé");
                    }
                }
                if b.button("Relancer").clicked() {
                    restart = Some(first + k);
                }
            }
            ui.painter().rect_filled(body, 0.0, theme::get().canvas);
            if let Some(p) = t.pty.as_mut() {
                if p.show(ui, body.shrink(8.0), focused, focused && self.grab) {
                    act = Some(t.id);
                }
            }
            if focused && n > 1 {
                ui.painter().rect_stroke(
                    rect,
                    0.0,
                    (1.0, cx.theme.accent),
                    egui::StrokeKind::Inside,
                );
            }
        }
        self.grab = false;
        if let Some(id) = act {
            self.active = id;
        }
        if let Some(i) = restart {
            let mut t = self.tabs.remove(i);
            self.spawn(cx.ctx, &mut t);
            self.tabs.insert(i, t);
            self.grab = true;
        }
    }

    fn panel(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        ui.add_space(4.0);
        ui::tab_bar(
            ui,
            &mut self.src,
            &[
                (Src::Daemon, "Daemon"),
                (Src::Local, "Transcripts"),
                (Src::Trees, "Worktrees"),
            ],
        );
        let w = ui.available_width() - 40.0;
        ui::search_field(ui, &mut self.q, "Rechercher…", w);
        let projects = cx.get::<List<Project>>(keys::PROJECTS, "/projects").data;
        let projects: Vec<Project> = projects.map(|p| p.0.clone()).unwrap_or_default();
        let pname = |id: &Option<String>| {
            projects
                .iter()
                .find(|p| Some(&p.id) == id.as_ref())
                .map_or("Tous les projets".to_string(), |p| p.name.clone())
        };
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("term_proj")
                .selected_text(pname(&self.project))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.project, None, "Tous les projets");
                    for p in &projects {
                        ui.selectable_value(&mut self.project, Some(p.id.clone()), &p.name);
                    }
                });
            if self.src == Src::Daemon {
                egui::ComboBox::from_id_salt("term_status")
                    .selected_text(if self.status.is_empty() {
                        "Statut"
                    } else {
                        &self.status
                    })
                    .show_ui(ui, |ui| {
                        for s in ["", "running", "waiting_human", "done", "failed"] {
                            ui.selectable_value(
                                &mut self.status,
                                s.to_string(),
                                if s.is_empty() { "Tous" } else { s },
                            );
                        }
                    });
            }
        });
        let pid = self.project.clone().or_else(|| cx.project.clone());
        let ppath = projects
            .iter()
            .find(|p| Some(&p.id) == pid.as_ref())
            .map(|p| p.path.clone());
        ui.separator();
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if self.src == Src::Trees {
                    return self.trees(ui, cx, &projects);
                }
                let key = format!("sessions/list/{}", self.project.as_deref().unwrap_or("all"));
                let mut path = "/sessions?limit=100".to_string();
                if let Some(p) = &self.project {
                    path.push_str(&format!("&projectId={p}"));
                }
                let d = cx.get::<List<DSession>>(&key, &path);
                let dl: Vec<DSession> = d.data.as_deref().map(|l| l.0.clone()).unwrap_or_default();
                let local = self.src == Src::Local;
                let ll: Vec<Transcript> = match (&pid, local) {
                    (Some(p), true) => cx
                        .get::<List<Transcript>>(
                            &format!("projects/claude/{p}"),
                            &format!("/projects/{p}/claude-sessions"),
                        )
                        .data
                        .as_deref()
                        .map(|l| l.0.clone())
                        .unwrap_or_default(),
                    _ => Vec::new(),
                };
                if local && pid.is_none() {
                    ui::muted(ui, "Choisissez un projet.");
                }
                let cwd = ppath.as_deref().unwrap_or(".");
                let status = if local { "" } else { self.status.as_str() };
                let mut rows = sessions::merge(&dl, &ll, cwd, &self.q, status);
                // Transcripts tab: only the transcripts (daemon rows live in the other tab).
                rows.retain(|r| r.status.is_empty() == local);
                if rows.is_empty() && d.fetching {
                    ui::muted(ui, "Chargement…");
                }
                for (i, r) in rows.iter().enumerate() {
                    self.row(ui, cx, i, r);
                }
            });
    }

    fn row(&mut self, ui: &mut egui::Ui, cx: &mut Cx, i: usize, r: &sessions::Row) {
        ui::card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(&r.title).family(crate::theme::bold_family()));
                if !r.status.is_empty() {
                    ui::pill(ui, &r.status, Tone::of_status(&r.status));
                }
            });
            if !r.sub.is_empty() {
                ui::muted(ui, &r.sub);
            }
            if let Some(ms) = crate::format::parse_rfc3339(&r.when) {
                ui::muted(ui, &crate::format::relative(ms, crate::format::now_ms()));
            }
            ui.horizontal(|ui| {
                if r.driven {
                    ui.colored_label(Tone::Warn.color(), "pilotée par le daemon");
                    if ui.button("Ouvrir le ticket").clicked() {
                        match &r.ticket {
                            Some(k) => cx.open_issue(k),
                            None => cx.go(Route::Board),
                        }
                    }
                } else if let Some(id) = &r.claude_id {
                    if ui.button("Reprendre").clicked() {
                        self.open_resume(cx.ctx, &r.cwd, id, &r.title);
                    }
                } else {
                    ui.add_enabled(false, egui::Button::new("Reprendre"))
                        .on_disabled_hover_text("Pas d'identifiant de session Claude");
                }
                if ui.button("Shell").clicked() {
                    self.open_shell(cx.ctx, &r.cwd);
                }
            });
            let _ = i;
        });
    }

    fn trees(&mut self, ui: &mut egui::Ui, cx: &mut Cx, projects: &[Project]) {
        let w = cx.get::<List<Worktree>>(keys::WORKTREES, "/worktrees").data;
        let list: Vec<Worktree> = w.as_deref().map(|l| l.0.clone()).unwrap_or_default();
        let mut targets: Vec<(String, String, String)> = Vec::new(); // title, sub, path
        let q = self.q.trim().to_lowercase();
        for p in projects
            .iter()
            .filter(|p| self.project.as_ref().is_none_or(|s| *s == p.id))
        {
            if q.is_empty()
                || p.name.to_lowercase().contains(&q)
                || p.path.to_lowercase().contains(&q)
            {
                targets.push((p.name.clone(), p.path.clone(), p.path.clone()));
            }
        }
        for t in sessions::filter_worktrees(&list, self.project.as_deref(), &self.q) {
            targets.push((
                t.key.clone(),
                format!("{} · {}", t.branch, t.path),
                t.path.clone(),
            ));
        }
        for (title, sub, path) in targets {
            ui::card(ui, |ui| {
                ui.label(RichText::new(&title).family(crate::theme::bold_family()));
                ui::muted(ui, &sub);
                ui.horizontal(|ui| {
                    if ui.button("Nouvelle session Claude").clicked() {
                        self.open_new(cx.ctx, &path, &title);
                    }
                    if ui.button("Shell").clicked() {
                        self.open_shell(cx.ctx, &path);
                    }
                });
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_round_trip() {
        let s = Saved {
            layout: Layout::Grid,
            scrollback: 1234,
            claude_args: "--model x".into(),
            open: vec![
                SavedTab {
                    cwd: "D:/p".into(),
                    kind: Kind::Claude,
                    title: "A".into(),
                    claude_session_id: Some("abc-1".into()),
                },
                SavedTab {
                    cwd: "D:/q".into(),
                    kind: Kind::Shell,
                    title: "Shell".into(),
                    claude_session_id: None,
                },
            ],
            ..Default::default()
        };
        let back: Saved = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        // Settings live in `cx.prefs()`; only the open tabs go to the file.
        assert_eq!(back.open, s.open);
        let d: Saved = serde_json::from_str("{}").unwrap();
        assert_eq!(
            (d.scrollback, d.claude_cmd.as_str(), d.layout),
            (5000, "claude", Layout::One)
        );
    }

    #[test]
    fn claude_command_line() {
        let c = Saved {
            claude_args: "--x".into(),
            ..Default::default()
        };
        assert_eq!(claude_line(&c, None), "& claude --x");
        assert_eq!(
            claude_line(&c, Some("ab-12")),
            "& claude --x --resume ab-12"
        );
        assert_eq!(claude_line(&c, Some("a; rm")), "& claude --x");
    }
}
