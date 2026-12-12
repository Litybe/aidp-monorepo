//! Graphical session view: a calm, readable chat/activity UI over a daemon structured session
//! (history, `POST /sessions`, SSE stream, reply / interrupt / cancel). Alternative to the terminal tab.
mod cards;
mod input;
mod model;
mod net;
mod pics;
mod side;
mod style;
mod toolview;

use crate::api::client::Client;
use crate::theme::conv;
use cards::Cx;
use egui::{Color32, Id, RichText, Ui};
use egui_commonmark::CommonMarkCache;
use egui_phosphor::regular as ph;
use model::{Feed, Node};
use net::{Msg, Net, Retry, SessionActivity, SessionGit, SessionPr};
use std::sync::atomic::{AtomicU64, Ordering};
use style::View;

/// Blocking native folder dialog, opened at `start` when it is a directory.
pub fn pick_folder(start: &str) -> Option<String> {
    let mut dlg = rfd::FileDialog::new();
    if std::path::Path::new(start).is_dir() {
        dlg = dlg.set_directory(start);
    }
    dlg.pick_folder().map(|p| p.to_string_lossy().into_owned())
}

pub struct Readability {
    pub font_size: f32,
    pub line_spacing: f32,
    pub soft_theme: bool,
    /// Side panel of the session open (when the window is wide enough).
    pub side_panel: bool,
    /// Set by the view when the user flips the panel; the owner of the prefs persists it.
    pub side_toggled: std::cell::Cell<Option<bool>>,
    /// Set by the header button; the owner switches the tab to the raw terminal.
    pub to_terminal: std::cell::Cell<bool>,
}

impl Default for Readability {
    fn default() -> Self {
        Self {
            font_size: 16.0,
            line_spacing: 1.4,
            soft_theme: true,
            side_panel: true,
            side_toggled: std::cell::Cell::new(None),
            to_terminal: std::cell::Cell::new(false),
        }
    }
}

pub struct GraphicStart {
    pub cwd: String,
    /// "" = claude.
    pub provider: String,
    pub provider_session_id: Option<String>,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub title: String,
    /// Daemon session replayed and followed instead of the provider transcript (a headless Studio/phone chat).
    pub follow: Option<String>,
    /// Raised when the process that held the provider session is gone; the first start waits for it.
    pub gate: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
}

static NEXT_UID: AtomicU64 = AtomicU64::new(1);

pub struct GraphicSession {
    uid: u64,
    start: GraphicStart,
    net: Net,
    /// Models the provider offers (id, label).
    models: Vec<(String, String)>,
    feed: Feed,
    /// Live daemon session (`None` before the first send and after it ended).
    daemon_id: Option<String>,
    turn_running: bool,
    input: String,
    banner: Option<(String, Retry)>,
    /// User texts shown locally, to drop their echo from the stream.
    echoed: Vec<String>,
    md: CommonMarkCache,
    /// Measured height of each top-level node (0 = unknown) and the layout it was measured for.
    heights: Vec<f32>,
    layout_key: (u32, u32, u32),
    /// Git context of the session (branch, CI, PR) and when it was last asked for.
    git: Option<SessionGit>,
    git_asked: Option<std::time::Instant>,
    /// Sub-agents and background runs, polled while the session works, and whether the list is open.
    activity: SessionActivity,
    activity_asked: Option<std::time::Instant>,
    activity_open: bool,
    /// Files changed by the session (side panel) and when they were last asked for.
    changes: net::SessionChanges,
    changes_asked: Option<std::time::Instant>,
    pics: pics::Pics,
    /// Context fill of the session and when it was last asked for.
    context: Option<crate::api::types::ContextUsage>,
    context_asked: Option<std::time::Instant>,
}

const GIT_REFRESH: std::time::Duration = std::time::Duration::from_secs(60);
const CONTEXT_REFRESH: std::time::Duration = std::time::Duration::from_secs(5);
const CHANGES_REFRESH: std::time::Duration = std::time::Duration::from_secs(10);
const ACTIVITY_REFRESH: std::time::Duration = std::time::Duration::from_secs(3);

impl GraphicSession {
    pub fn new(client: Client, ctx: egui::Context, start: GraphicStart) -> Self {
        let net = Net::new(client, ctx.clone(), start.gate.clone());
        match (&start.follow, &start.provider_session_id) {
            (Some(daemon), _) => net.watch(daemon),
            (None, Some(id)) => net.load_history(&start.provider, id, &start.cwd),
            _ => {}
        }
        net.fetch_models(if start.provider.is_empty() {
            "claude"
        } else {
            &start.provider
        });
        if start.follow.is_none() {
            net.fetch_commands_for_cwd(&start.cwd);
        }
        let feed = Feed {
            provider_session_id: start.provider_session_id.clone(),
            ..Feed::default()
        };
        let pics = pics::Pics::new(ctx, net.clone());
        Self {
            uid: NEXT_UID.fetch_add(1, Ordering::Relaxed),
            start,
            net,
            models: Vec::new(),
            feed,
            daemon_id: None,
            turn_running: false,
            input: String::new(),
            banner: None,
            echoed: Vec::new(),
            md: CommonMarkCache::default(),
            heights: Vec::new(),
            layout_key: (0, 0, 0),
            git: None,
            git_asked: None,
            activity: SessionActivity::default(),
            activity_asked: None,
            activity_open: false,
            changes: net::SessionChanges::default(),
            changes_asked: None,
            context: None,
            context_asked: None,
            pics,
        }
    }

    pub fn is_busy(&self) -> bool {
        self.turn_running || self.feed.has_pending_question()
    }

    pub fn provider_session_id(&self) -> Option<String> {
        self.feed
            .provider_session_id
            .clone()
            .or_else(|| self.start.provider_session_id.clone())
    }

    /// Cancels the live daemon session (also one being created) and stops the stream thread. The flag rises
    /// once no process is left, so the provider session can be resumed elsewhere.
    pub fn stop(&mut self) -> std::sync::Arc<std::sync::atomic::AtomicBool> {
        self.daemon_id = None;
        self.turn_running = false;
        self.net.stop()
    }

    fn drain(&mut self) {
        for m in self.net.drain() {
            match m {
                Msg::Image(path, image) => self.pics.finish(path, image),
                Msg::History(evs) => {
                    self.feed.apply_history(&evs);
                    self.heights.clear();
                    self.banner = None;
                }
                Msg::Event(e) => self.on_event(&e),
                Msg::Models(m) => self.models = m,
                Msg::Git(git) => self.git = git.map(|g| *g),
                Msg::Activity(a) => self.activity = a,
                Msg::Context(c) => self.context = c,
                Msg::Changes(c) => self.changes = c,
                Msg::Commands(items) => self.feed.caps.slash_items = items,
                Msg::Started(id) => {
                    self.net.fetch_commands(&id);
                    self.daemon_id = Some(id);
                    self.banner = None;
                }
                Msg::Done(status) => {
                    self.daemon_id = None;
                    self.turn_running = false;
                    if status.contains("fail") || status.contains("error") {
                        self.feed
                            .nodes
                            .push(Node::Notice(format!("Session terminée ({status})")));
                    }
                }
                Msg::Failed(msg, retry) => {
                    self.turn_running = false;
                    self.banner = Some((msg, retry));
                }
            }
        }
    }

    fn on_event(&mut self, e: &serde_json::Value) {
        let kind = e
            .get("kind")
            .and_then(|k| k.as_str())
            .unwrap_or_default()
            .replace('_', "")
            .to_lowercase();
        if kind == "usermessage" {
            let text = e.get("text").and_then(|t| t.as_str()).unwrap_or_default();
            if let Some(i) = self.echoed.iter().position(|t| t == text) {
                self.echoed.remove(i);
                return;
            }
        }
        self.feed.apply(e);
        if matches!(kind.as_str(), "turnend" | "error") {
            self.turn_running = false;
        }
    }

    /// Sends `text` to the live session, or starts one (resuming the provider session) on the first message.
    fn dispatch(&mut self, text: String) {
        self.turn_running = true;
        self.banner = None;
        match &self.daemon_id {
            Some(id) => self
                .net
                .reply(id, model::text_body(&text), Retry::Send(text)),
            None => {
                let resume = self.provider_session_id();
                let m = self
                    .feed
                    .caps
                    .model
                    .clone()
                    .or_else(|| self.start.model.clone());
                self.net.start(&self.start, resume, m, text);
            }
        }
    }

    fn send(&mut self, text: String) {
        let text = text.trim().to_string();
        self.feed.nodes.push(Node::User(text.clone()));
        self.echoed.push(text.clone());
        self.dispatch(text);
    }

    fn retry(&mut self) {
        let Some((_, r)) = self.banner.take() else {
            return;
        };
        match r {
            Retry::History => {
                if let Some(id) = &self.start.provider_session_id {
                    self.net
                        .load_history(&self.start.provider, id, &self.start.cwd);
                }
            }
            Retry::Send(t) => self.dispatch(t),
            Retry::Body(b) => {
                if let Some(id) = &self.daemon_id {
                    self.net.reply(id, b.clone(), Retry::Body(b));
                }
            }
        }
    }

    pub fn ui(&mut self, ui: &mut Ui, read: &Readability) {
        self.drain();
        let sid = self.daemon_id.clone().or_else(|| self.start.follow.clone());
        if let Some(id) = &sid {
            if self.git_asked.is_none_or(|t| t.elapsed() >= GIT_REFRESH) {
                self.git_asked = Some(std::time::Instant::now());
                self.net.fetch_git(id);
            }
        }
        let working = self.is_busy() || self.feed.has_running_tool() || self.activity.total > 0;
        if let Some(id) = &sid {
            let every = if working {
                CONTEXT_REFRESH
            } else {
                GIT_REFRESH
            };
            if self.context_asked.is_none_or(|t| t.elapsed() >= every) {
                self.context_asked = Some(std::time::Instant::now());
                self.net.fetch_context(id);
            }
        }
        if let (Some(id), true) = (&self.daemon_id, working) {
            if self
                .activity_asked
                .is_none_or(|t| t.elapsed() >= ACTIVITY_REFRESH)
            {
                self.activity_asked = Some(std::time::Instant::now());
                self.net.fetch_activity(id);
            }
            ui.ctx().request_repaint_after(ACTIVITY_REFRESH);
        }
        let wide = ui.available_width() >= side::MIN_AVAIL;
        if let (Some(id), true) = (&sid, wide && read.side_panel) {
            // Live session: every 10 s; otherwise once (the files no longer move).
            let again = if working {
                self.changes_asked
                    .is_none_or(|t| t.elapsed() >= CHANGES_REFRESH)
            } else {
                self.changes_asked.is_none()
            };
            if again {
                self.changes_asked = Some(std::time::Instant::now());
                self.net.fetch_changes(id);
            }
            if working {
                ui.ctx().request_repaint_after(CHANGES_REFRESH);
            }
        }
        let v = View::new(read);
        self.pics.session = self.daemon_id.clone().or_else(|| self.start.follow.clone());
        ui.scope(|ui| {
            v.apply(ui);
            self.body(ui, &v, read, wide);
        });
        self.pics.lightbox(ui.ctx());
        if self.turn_running || self.feed.has_running_tool() {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(200));
        }
    }

    fn body(&mut self, ui: &mut Ui, v: &View, read: &Readability, wide: bool) {
        let uid = self.uid;
        let mut replies = Vec::new();
        let mut act = None;
        let mut retry = false;
        if wide && read.side_panel {
            let images = side::images(&self.feed.nodes);
            egui::SidePanel::right(Id::new(("gfx_side", uid)))
                .default_width(side::WIDTH)
                .width_range(240.0..=520.0)
                .frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(12, 8)))
                .show_inside(ui, |ui| {
                    let data = side::Data {
                        git: self.git.as_ref(),
                        activity: &self.activity,
                        changes: &self.changes,
                        images: &images,
                        cwd: &self.start.cwd,
                        context: self.context.as_ref(),
                    };
                    side::show(ui, v, &mut self.pics, &data);
                });
        }
        if wide || self.git.as_ref().is_some_and(|g| g.branch.is_some()) || self.activity.total > 0
        {
            egui::TopBottomPanel::top(Id::new(("gfx_head", uid)))
                .frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(16, 6)))
                .show_inside(ui, |ui| column(ui, |ui| self.header(ui, v, read, wide)));
        }
        egui::TopBottomPanel::bottom(Id::new(("gfx_in", uid)))
            .frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(16, 8)))
            .show_inside(ui, |ui| {
                column(ui, |ui| {
                    if let Some((msg, _)) = &self.banner {
                        v.card(ui, v.red, v.card, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(v.ico(&format!("{} {msg}", ph::WARNING), v.red));
                                retry |= ui
                                    .button(v.ico(
                                        &format!("{} Réessayer", ph::ARROW_CLOCKWISE),
                                        Color32::PLACEHOLDER,
                                    ))
                                    .clicked();
                            });
                        });
                    }
                    let mut cx = Cx {
                        v,
                        pics: &mut self.pics,
                        md: &mut self.md,
                        replies: Vec::new(),
                    };
                    if let Some(q) = self.feed.pending_question() {
                        v.card(ui, v.warn, v.card, |ui| {
                            cards::question(ui, &mut cx, q, "pin")
                        });
                    }
                    replies.append(&mut cx.replies);
                    let busy = self.turn_running || self.feed.pending_question().is_some();
                    act = input::bar(
                        ui,
                        v,
                        Id::new(("gfx_text", uid)),
                        &mut self.input,
                        &self.feed.caps,
                        busy,
                    );
                    self.status_line(ui, v);
                });
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::new())
            .show_inside(ui, |ui| {
                let working = self.is_busy() || self.feed.has_running_tool();
                self.feed_ui(ui, v, &mut replies, working)
            });
        if retry {
            self.retry();
        }
        if let Some(id) = self.daemon_id.clone() {
            for b in replies {
                self.turn_running = true;
                self.net.reply(&id, b.clone(), Retry::Body(b));
            }
        }
        match act {
            Some(input::Act::Send(t)) => self.send(t),
            Some(input::Act::Interrupt) => {
                if let Some(id) = &self.daemon_id {
                    self.net.interrupt(id);
                }
            }
            None => {}
        }
    }

    /// Header chips: branch, worktree, CI, PR (from `/git`) and the running sub-agents.
    fn header(&mut self, ui: &mut Ui, v: &View, read: &Readability, wide: bool) {
        let mut toggle = false;
        ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
            if wide {
                let b = egui::Button::new(v.ico(ph::SIDEBAR_SIMPLE, Color32::PLACEHOLDER))
                    .selected(read.side_panel);
                if ui.add(b).on_hover_text("Barre git").clicked() {
                    read.side_toggled.set(Some(!read.side_panel));
                }
            }
            let term = egui::Button::new(v.ico(ph::TERMINAL_WINDOW, Color32::PLACEHOLDER));
            let r = ui
                .add_enabled(!self.is_busy(), term)
                .on_hover_text("Terminal")
                .on_disabled_hover_text("Attends la fin du tour de l'agent");
            if r.clicked() {
                read.to_terminal.set(true);
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::TOP), |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    toggle = self.header_chips(ui, v);
                });
            });
        });
        if toggle {
            self.activity_open = !self.activity_open;
        }
        if self.activity_open {
            for line in activity_lines(&self.activity, now_ms()) {
                ui.label(v.dim(line));
            }
        }
    }

    /// Chips of the header; true when the activity chip was clicked.
    fn header_chips(&self, ui: &mut Ui, v: &View) -> bool {
        let mut toggle = false;
        {
            if let Some(g) = &self.git {
                if let Some(b) = &g.branch {
                    let r = v.chip(ui, conv::INK_MUTED, &format!("{} {b}", ph::GIT_BRANCH));
                    if let Some(root) = &g.worktree_root {
                        r.on_hover_text(root);
                    }
                }
                if g.is_worktree {
                    ui.label(
                        RichText::new(ph::TREE_STRUCTURE)
                            .font(crate::theme::icon(14.0))
                            .color(conv::INK_FAINT),
                    )
                    .on_hover_text(g.worktree_root.as_deref().unwrap_or("worktree"));
                }
                if let Some(ci) = &g.ci {
                    ci_chip(ui, v, ci);
                }
                if let Some(pr) = &g.pr {
                    pr_chip(ui, v, pr);
                }
            }
            if self.activity.total > 0 {
                let r = v
                    .chip(
                        ui,
                        conv::ACCENT,
                        &format!("{} {} en cours", ph::ROBOT, self.activity.total),
                    )
                    .on_hover_text("Sous-agents et tâches de fond actifs")
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                toggle = r.clicked();
            }
        }
        toggle
    }

    /// Provider id (pixel font), model picker and key hints under the composer.
    fn status_line(&mut self, ui: &mut Ui, v: &View) {
        let busy = self.is_busy();
        ui.horizontal(|ui| {
            let provider = if self.start.provider.is_empty() {
                "claude"
            } else {
                &self.start.provider
            };
            ui.label(v.agent_id(provider));
            let current = self
                .feed
                .caps
                .model
                .clone()
                .or_else(|| self.start.model.clone());
            if self.models.is_empty() {
                let model = current.as_deref().unwrap_or("modèle par défaut");
                ui.label(v.dim(model));
            } else {
                let mut chosen = current.clone();
                let text = self
                    .models
                    .iter()
                    .find(|(id, _)| Some(id) == current.as_ref())
                    .map_or_else(
                        || current.clone().unwrap_or_else(|| "Par défaut".into()),
                        |(_, l)| l.clone(),
                    );
                ui.add_enabled_ui(!busy, |ui| {
                    egui::ComboBox::from_id_salt(self.uid)
                        .height(260.0)
                        .selected_text(RichText::new(text).font(conv::font(conv::SANS, 12.0)))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut chosen, None, "Par défaut");
                            for (id, label) in &self.models {
                                ui.selectable_value(&mut chosen, Some(id.clone()), label);
                            }
                        });
                });
                if chosen != current {
                    self.start.model = chosen.clone();
                    self.feed.caps.model = chosen;
                    self.daemon_id = None;
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new("⏎ envoyer  ⇧⏎ ligne  / commandes")
                        .font(conv::font(conv::SANS, 11.0))
                        .color(conv::INK_FAINT),
                );
                if let Some(c) = self.context.as_ref().filter(|c| c.window > 0.0) {
                    side::context_gauge(ui, c, current.as_deref());
                }
            });
        });
    }

    fn feed_ui(
        &mut self,
        ui: &mut Ui,
        v: &View,
        replies: &mut Vec<serde_json::Value>,
        working: bool,
    ) {
        let key = (
            ui.available_width() as u32,
            (v.size * 10.0) as u32,
            (v.lh * 100.0) as u32,
        );
        if key != self.layout_key {
            self.layout_key = key;
            self.heights.clear();
        }
        self.heights.resize(self.feed.nodes.len(), 0.0);
        let agent = if self.start.provider.is_empty() {
            "claude".to_string()
        } else {
            self.start.provider.clone()
        };
        let model = self
            .feed
            .caps
            .model
            .clone()
            .or_else(|| self.start.model.clone());
        let waiting = self.feed.pending_question().is_some();
        let Self {
            feed,
            md,
            heights,
            uid,
            pics,
            ..
        } = self;
        let mut cx = Cx {
            v,
            pics,
            md,
            replies: Vec::new(),
        };
        let layout = Layout::of(&feed.nodes);
        let last = feed.nodes.len().saturating_sub(12);
        egui::ScrollArea::vertical()
            .id_salt(("gfx_feed", *uid))
            .auto_shrink([false, false])
            .stick_to_bottom(true)
            .show(ui, |ui| {
                column(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.visuals_mut().indent_has_left_vline = true;
                    if feed.nodes.is_empty() {
                        ui.label(v.dim("Écrivez un message pour démarrer la conversation."));
                    }
                    let (w, clip) = (ui.available_width(), ui.clip_rect());
                    let mut shown = false;
                    for (i, n) in feed.nodes.iter_mut().enumerate() {
                        let gid = layout.run[i].map(|r| ui.id().with(("grp", *uid, r.start)));
                        let open = match (layout.run[i], gid) {
                            (Some(r), Some(g)) => cards::group_open(ui, g, r.failed),
                            _ => true,
                        };
                        let head = layout.run[i].is_some_and(|r| r.start == i);
                        if !open && !head {
                            continue;
                        }
                        if shown {
                            let tight = layout.plain[i] && !head && layout.plain[i - 1];
                            ui.add_space(if tight {
                                conv::GAP_TOOL
                            } else {
                                conv::GAP_ITEM
                            });
                        }
                        shown = true;
                        let (top, h) = (ui.cursor().min.y, heights[i]);
                        // Off-screen nodes with a known height are skipped (virtualised); the newest are always drawn.
                        if h > 0.0
                            && i < last
                            && (top + h < clip.min.y - 300.0 || top > clip.max.y + 300.0)
                        {
                            ui.allocate_space(egui::vec2(w, h));
                            continue;
                        }
                        let r = ui.scope(|ui| {
                            if layout.speaks[i] {
                                ui.horizontal(|ui| {
                                    ui.label(v.agent_id(&agent));
                                    if let Some(m) = &model {
                                        ui.label(
                                            RichText::new(m.as_str())
                                                .font(conv::font(conv::SANS, 11.0))
                                                .color(conv::INK_FAINT),
                                        );
                                    }
                                });
                                ui.add_space(6.0);
                            }
                            let salt = format!("n{i}");
                            match (layout.run[i], gid) {
                                (Some(r), Some(g)) => {
                                    let open = if head {
                                        cards::tool_group(ui, g, r.len, r.failed, r.running)
                                    } else {
                                        true
                                    };
                                    if open {
                                        if head {
                                            ui.add_space(conv::GAP_TOOL);
                                        }
                                        ui.indent(salt.as_str(), |ui| {
                                            cards::node(ui, &mut cx, n, &salt)
                                        });
                                    }
                                }
                                _ => cards::node(ui, &mut cx, n, &salt),
                            }
                        });
                        heights[i] = r.response.rect.height();
                    }
                    if working {
                        ui.add_space(conv::GAP_ITEM);
                        working_line(ui, waiting);
                    }
                    ui.add_space(32.0);
                });
            });
        replies.append(&mut cx.replies);
    }
}

/// Reading column: centered, at most `COLUMN_W` wide.
fn column<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let avail = ui.available_rect_before_wrap();
    let w = avail.width().min(conv::COLUMN_W);
    let rect = egui::Rect::from_min_size(
        egui::pos2(avail.center().x - w / 2.0, avail.min.y),
        egui::vec2(w, avail.height()),
    );
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), add)
        .inner
}

/// `Travaille…` under the feed: amber spinner and a blinking block.
fn working_line(ui: &mut Ui, waiting: bool) {
    ui.horizontal(|ui| {
        ui.add(egui::Spinner::new().size(12.0).color(conv::ACCENT));
        let text = if waiting {
            "En attente de votre réponse"
        } else {
            "Travaille…"
        };
        ui.label(
            RichText::new(text)
                .font(conv::font(conv::SANS, 13.0))
                .color(conv::INK_FAINT),
        );
        let (rect, _) = ui.allocate_exact_size(egui::vec2(7.0, 14.0), egui::Sense::hover());
        if ((ui.input(|i| i.time) / 0.55) as u64).is_multiple_of(2) {
            ui.painter().rect_filled(rect, 0.0, conv::ACCENT);
        }
    });
}

/// A run of consecutive plain tool calls, folded into one line.
#[derive(Clone, Copy)]
struct Run {
    start: usize,
    len: usize,
    failed: usize,
    running: usize,
}

/// Per-node layout facts: run membership, plain tool calls, and who speaks first after the user.
struct Layout {
    run: Vec<Option<Run>>,
    plain: Vec<bool>,
    speaks: Vec<bool>,
}

impl Layout {
    fn of(nodes: &[Node]) -> Self {
        let plain: Vec<bool> = nodes
            .iter()
            .map(|n| matches!(n, Node::Tool(t) if !t.is_subagent() && t.name != "TodoWrite"))
            .collect();
        let mut run = vec![None; nodes.len()];
        let mut i = 0;
        while i < nodes.len() {
            if !plain[i] {
                i += 1;
                continue;
            }
            let end = (i..nodes.len()).find(|&j| !plain[j]).unwrap_or(nodes.len());
            if end - i >= 2 {
                let (mut failed, mut running) = (0, 0);
                for n in &nodes[i..end] {
                    if let Node::Tool(t) = n {
                        match &t.result {
                            Some((_, true)) => failed += 1,
                            None if !t.stale => running += 1,
                            _ => {}
                        }
                    }
                }
                let r = Run {
                    start: i,
                    len: end - i,
                    failed,
                    running,
                };
                run[i..end].iter_mut().for_each(|x| *x = Some(r));
            }
            i = end;
        }
        let speaks = (0..nodes.len())
            .map(|i| {
                !matches!(nodes[i], Node::User(_))
                    && (i == 0 || matches!(nodes[i - 1], Node::User(_)))
            })
            .collect();
        Self { run, plain, speaks }
    }
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// `12 s` / `3 min 05 s` since `started_at` (epoch ms).
fn elapsed_text(started_at: u64, now: u64) -> String {
    let secs = now.saturating_sub(started_at) / 1000;
    if secs < 60 {
        format!("{secs} s")
    } else {
        format!("{} min {:02} s", secs / 60, secs % 60)
    }
}

/// One line per running sub-agent and background run, for the expandable list.
fn activity_lines(activity: &SessionActivity, now: u64) -> Vec<String> {
    let agents = activity.subagents.iter().map(|s| {
        let age = s
            .started_at
            .map_or(String::new(), |t| format!(" · {}", elapsed_text(t, now)));
        let indent = if s.parent_id.is_some() { "  " } else { "" };
        format!("{indent}{} {}{age}", ph::ROBOT, s.label)
    });
    let runs = activity.background.iter().map(|b| {
        let progress = b
            .progress
            .as_deref()
            .map_or(String::new(), |p| format!(" · {p}"));
        format!("{} {} ({}){progress}", ph::TIMER, b.label, b.status)
    });
    agents.chain(runs).collect()
}

fn pr_tooltip(pr: &SessionPr) -> String {
    let mut lines = vec![pr.title.clone().unwrap_or_default()];
    if !pr.checks.failed.is_empty() {
        lines.push(format!("Checks en échec : {}", pr.checks.failed.join(", ")));
    }
    if pr.checks.pending > 0 {
        lines.push(format!("{} check(s) en cours", pr.checks.pending));
    }
    if let Some(reason) = &pr.blocked_reason {
        lines.push(format!("Bloquée : {reason}"));
    }
    lines.push("Clic : ouvrir la PR".into());
    lines.join(
        "
",
    )
}

fn open_url(r: &egui::Response, url: &Option<String>) {
    if let (true, Some(url)) = (r.clicked(), url) {
        crate::pages::issue::util::open_in_browser(url);
    }
}

/// `CI ok` / `CI en cours` / `CI en échec` of the branch head; hidden without any run.
fn ci_chip(ui: &mut Ui, v: &View, ci: &net::SessionCi) {
    let (tone, icon, label) = match ci.verdict.as_str() {
        "passed" => (conv::OK, ph::CHECK, "CI ok"),
        "pending" => (conv::ACCENT, ph::LIGHTNING, "CI en cours"),
        "failed" => (conv::ERR, ph::X, "CI en échec"),
        _ => return,
    };
    let tip = if ci.failed.is_empty() {
        String::new()
    } else {
        format!("Checks en échec : {}", ci.failed.join(", "))
    };
    let r = v
        .chip(ui, tone, &format!("{icon} {label}"))
        .on_hover_text(tip)
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    open_url(&r, &ci.url);
}

/// `PR #N ouverte`: merged violet, closed red, the rest neutral.
fn pr_chip(ui: &mut Ui, v: &View, pr: &SessionPr) {
    let state = if pr.is_draft {
        "brouillon"
    } else {
        match pr.state.as_str() {
            "open" => "ouverte",
            "merged" => "fusionnée",
            "closed" => "fermée",
            _ => "",
        }
    };
    let tone = match pr.state.as_str() {
        "merged" => conv::MERGED,
        "closed" => conv::ERR,
        _ => conv::INK_MUTED,
    };
    let r = v
        .chip(
            ui,
            tone,
            &format!("{} PR #{} {state}", ph::GIT_PULL_REQUEST, pr.number),
        )
        .on_hover_text(pr_tooltip(pr))
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    open_url(&r, &pr.url);
}

#[cfg(test)]
mod pr_tests {
    use super::*;

    #[test]
    fn activity_lines_show_agents_with_age_and_runs() {
        let mut a = SessionActivity::default();
        a.subagents.push(net::ActivitySubagent {
            label: "Explorer".into(),
            started_at: Some(1_000),
            ..Default::default()
        });
        a.background.push(net::ActivityBackground {
            label: "Lot A".into(),
            status: "running".into(),
            progress: Some("dev [build] started".into()),
            ..Default::default()
        });
        let lines = activity_lines(&a, 66_000);
        assert!(lines[0].contains("Explorer") && lines[0].contains("1 min 05 s"));
        assert!(lines[1].contains("Lot A") && lines[1].contains("dev [build]"));
    }

    #[test]
    fn tooltip_lists_failed_checks_and_reason() {
        let mut pr = SessionPr::default();
        pr.checks.failed = vec!["lint".into()];
        pr.blocked_reason = Some("checks are failing".into());
        let t = pr_tooltip(&pr);
        assert!(t.contains("lint") && t.contains("checks are failing"));
    }
}
