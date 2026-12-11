//! Graphical session view: a calm, readable chat/activity UI over a daemon structured session
//! (history, `POST /sessions`, SSE stream, reply / interrupt / cancel). Alternative to the terminal tab.
mod cards;
mod input;
mod model;
mod net;
mod pics;
mod style;

use crate::api::client::Client;
use cards::Cx;
use egui::{Color32, Id, RichText, Ui};
use egui_commonmark::CommonMarkCache;
use egui_phosphor::regular as ph;
use model::{Feed, Node};
use net::{Msg, Net, Retry, SessionActivity, SessionPr};
use std::sync::atomic::{AtomicU64, Ordering};
use style::View;

/// What the daemon says when a session workspace is not under an allowed root or registered project.
const OUTSIDE_ROOTS: &str = "outside the allowed roots";
const OUTSIDE_ROOTS_FR: &str =
    "Ce dossier n'est pas autorisé par le daemon (racines autorisées / projets enregistrés).";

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
}

impl Default for Readability {
    fn default() -> Self {
        Self {
            font_size: 16.0,
            line_spacing: 1.4,
            soft_theme: true,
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
    /// PR of the session branch and when it was last asked for.
    pr: Option<SessionPr>,
    pr_asked: Option<std::time::Instant>,
    /// Sub-agents and background runs, polled while the session works, and whether the list is open.
    activity: SessionActivity,
    activity_asked: Option<std::time::Instant>,
    activity_open: bool,
    pics: pics::Pics,
}

const PR_REFRESH: std::time::Duration = std::time::Duration::from_secs(60);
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
            pr: None,
            pr_asked: None,
            activity: SessionActivity::default(),
            activity_asked: None,
            activity_open: false,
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
                Msg::Pr(pr) => self.pr = pr,
                Msg::Activity(a) => self.activity = a,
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
        if let Some(id) = &self.daemon_id {
            if self.pr_asked.is_none_or(|t| t.elapsed() >= PR_REFRESH) {
                self.pr_asked = Some(std::time::Instant::now());
                self.net.fetch_pr(id);
            }
        }
        let working = self.is_busy() || self.feed.has_running_tool() || self.activity.total > 0;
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
        let v = View::new(read);
        self.pics.session = self.daemon_id.clone().or_else(|| self.start.follow.clone());
        ui.scope(|ui| {
            v.apply(ui);
            self.body(ui, &v);
        });
        self.pics.lightbox(ui.ctx());
        if self.turn_running || self.feed.has_running_tool() {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(200));
        }
    }

    fn body(&mut self, ui: &mut Ui, v: &View) {
        let uid = self.uid;
        let mut replies = Vec::new();
        let mut act = None;
        let mut retry = false;
        egui::TopBottomPanel::bottom(Id::new(("gfx_in", uid)))
            .frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(4, 8)))
            .show_inside(ui, |ui| {
                if let Some((msg, _)) = &self.banner {
                    let outside = msg.contains(OUTSIDE_ROOTS);
                    let shown = if outside { OUTSIDE_ROOTS_FR } else { msg };
                    v.card(ui, v.red, v.card, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(v.ico(&format!("{} {shown}", ph::WARNING), v.red));
                            if outside
                                && ui
                                    .button(v.ico(
                                        &format!("{} Choisir un dossier", ph::FOLDER_OPEN),
                                        Color32::PLACEHOLDER,
                                    ))
                                    .clicked()
                            {
                                if let Some(dir) = pick_folder(&self.start.cwd) {
                                    self.start.cwd = dir;
                                    retry = true;
                                }
                            }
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
        egui::CentralPanel::default()
            .frame(egui::Frame::new())
            .show_inside(ui, |ui| self.feed_ui(ui, v, &mut replies));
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

    fn status_line(&mut self, ui: &mut Ui, v: &View) {
        let busy = self.is_busy();
        ui.horizontal(|ui| {
            let provider = if self.start.provider.is_empty() {
                "claude"
            } else {
                &self.start.provider
            };
            let current = self
                .feed
                .caps
                .model
                .clone()
                .or_else(|| self.start.model.clone());
            if self.models.is_empty() {
                let model = current.as_deref().unwrap_or("modèle par défaut");
                ui.label(v.dim(format!("{provider} · {model}")));
            } else {
                ui.label(v.dim(format!("{provider} ·")));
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
                        .selected_text(text)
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
            if busy {
                ui.add(egui::Spinner::new().size(v.size));
                let what = if self.feed.pending_question().is_some() {
                    "en attente de votre réponse"
                } else {
                    "travaille…"
                };
                ui.label(RichText::new(what).size(v.size * 0.9).color(v.amber));
            }
            if let Some(pr) = &self.pr {
                pr_badge(ui, v, pr);
            }
            if self.activity.total > 0 {
                let r = ui
                    .add(
                        egui::Label::new(
                            v.ico(&format!("{} {}", ph::GEAR, self.activity.total), v.amber),
                        )
                        .sense(egui::Sense::click()),
                    )
                    .on_hover_text("Sous-agents et tâches de fond actifs")
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                if r.clicked() {
                    self.activity_open = !self.activity_open;
                }
            }
        });
        if self.activity_open {
            for line in activity_lines(&self.activity, now_ms()) {
                ui.label(v.dim(line));
            }
        }
    }

    fn feed_ui(&mut self, ui: &mut Ui, v: &View, replies: &mut Vec<serde_json::Value>) {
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
        let last = feed.nodes.len().saturating_sub(12);
        egui::ScrollArea::vertical()
            .id_salt(("gfx_feed", *uid))
            .auto_shrink([false, false])
            .stick_to_bottom(true)
            .show(ui, |ui| {
                if feed.nodes.is_empty() {
                    ui.label(v.dim("Écrivez un message pour démarrer la conversation."));
                }
                let (w, clip) = (ui.available_width(), ui.clip_rect());
                for (i, n) in feed.nodes.iter_mut().enumerate() {
                    let (top, h) = (ui.cursor().min.y, heights[i]);
                    // Off-screen nodes with a known height are skipped (virtualised); the newest are always drawn.
                    if h > 0.0
                        && i < last
                        && (top + h < clip.min.y - 300.0 || top > clip.max.y + 300.0)
                    {
                        ui.allocate_space(egui::vec2(w, h));
                        continue;
                    }
                    let r = ui.scope(|ui| cards::node(ui, &mut cx, n, &format!("n{i}")));
                    heights[i] = r.response.rect.height();
                }
            });
        replies.append(&mut cx.replies);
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

/// Colour of the PR badge: grey draft/closed, red failed or blocked, yellow pending, green otherwise.
fn pr_tone(pr: &SessionPr, v: &View) -> egui::Color32 {
    if pr.is_draft || pr.state == "closed" {
        v.dim
    } else if pr.state == "merged" {
        v.green
    } else if pr.checks.verdict == "failed" || pr.blocked || pr.mergeable == "conflicting" {
        v.red
    } else if pr.checks.verdict == "pending" {
        v.amber
    } else {
        v.green
    }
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

fn pr_badge(ui: &mut Ui, v: &View, pr: &SessionPr) {
    let label = if pr.is_draft {
        format!("PR #{} (brouillon)", pr.number)
    } else {
        format!("PR #{}", pr.number)
    };
    let r = ui
        .add(
            egui::Label::new(
                RichText::new(label)
                    .size(v.size * 0.9)
                    .color(pr_tone(pr, v)),
            )
            .sense(egui::Sense::click()),
        )
        .on_hover_text(pr_tooltip(pr))
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    if let (true, Some(url)) = (r.clicked(), &pr.url) {
        crate::pages::issue::util::open_in_browser(url);
    }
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
