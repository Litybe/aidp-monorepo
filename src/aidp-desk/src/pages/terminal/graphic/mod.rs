//! Graphical session view: a calm, readable chat/activity UI over a daemon structured session
//! (history, `POST /sessions`, SSE stream, reply / interrupt / cancel). Alternative to the terminal tab.
mod cards;
mod input;
mod model;
mod net;
mod style;

use crate::api::client::Client;
use cards::Cx;
use egui::{Id, RichText, Ui};
use egui_commonmark::CommonMarkCache;
use egui_phosphor::regular as ph;
use model::{Feed, Node};
use net::{Msg, Net, Retry};
use std::sync::atomic::{AtomicU64, Ordering};
use style::View;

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
}

impl GraphicSession {
    pub fn new(client: Client, ctx: egui::Context, start: GraphicStart) -> Self {
        let net = Net::new(client, ctx, start.gate.clone());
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
                Msg::History(evs) => {
                    self.feed.apply_history(&evs);
                    self.heights.clear();
                    self.banner = None;
                }
                Msg::Event(e) => self.on_event(&e),
                Msg::Models(m) => self.models = m,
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
        let v = View::new(read);
        ui.scope(|ui| {
            v.apply(ui);
            self.body(ui, &v);
        });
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
                    v.card(ui, v.red, v.card, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(v.txt(format!("{} {msg}", ph::WARNING)).color(v.red));
                            retry = ui
                                .button(v.txt(format!("{} Réessayer", ph::ARROW_CLOCKWISE)))
                                .clicked();
                        });
                    });
                }
                let mut cx = Cx {
                    v,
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
        });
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
            ..
        } = self;
        let mut cx = Cx {
            v,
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
