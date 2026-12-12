//! Terminal host of the Sessions page: Claude Code sessions in embedded PTYs (tabs, 1 / 2 / 2x2 split), sessions panel on the left.
//! Terminals stay alive across page switches; only the visible ones are drawn.
pub mod graphic;
mod provider;
mod pty;
pub(crate) mod sessions;

use crate::actions::ActionState;
use crate::api::keys;
use crate::api::types::{List, Project};
use crate::cx::Cx;
use crate::nav::SessionRequest;
use crate::providers::ProvidersView;
use crate::theme;
use crate::ui::{self, Tone};
use egui::{pos2, vec2, Pos2, Rect, RichText, Vec2};
use graphic::{GraphicSession, GraphicStart, Readability};
use pty::Pty;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    #[default]
    Claude,
    Shell,
}

/// How a session tab is shown: the CLI's own terminal, or the structured chat view.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum View {
    #[default]
    Terminal,
    Graphic,
}

impl View {
    /// Pref value (`session_view`): anything but `graphic` is the terminal.
    pub fn from_pref(v: Option<&str>) -> View {
        if v == Some("graphic") {
            View::Graphic
        } else {
            View::Terminal
        }
    }
    pub fn pref(self) -> &'static str {
        match self {
            View::Terminal => "terminal",
            View::Graphic => "graphic",
        }
    }
}

pub const PREF_VIEW: &str = "session_view";
pub const PREF_FONT: &str = "graphic_font_size";
pub const PREF_SPACING: &str = "graphic_line_spacing";
pub const PREF_SOFT: &str = "graphic_soft_theme";
pub const PREF_SIDE: &str = "graphic_side_panel";

/// Saves the side panel state when the user flipped it during this frame.
fn save_side(p: &mut crate::config::Prefs, rd: &Readability) {
    if let Some(open) = rd.side_toggled.take() {
        p.set(PREF_SIDE, &open.to_string());
    }
}

/// Readability of the graphic view, from the prefs (bounded).
pub fn readability(p: &crate::config::Prefs) -> Readability {
    let d = Readability::default();
    Readability {
        font_size: p
            .parse::<f32>(PREF_FONT)
            .map_or(d.font_size, |v| v.clamp(12.0, 28.0)),
        line_spacing: p
            .parse::<f32>(PREF_SPACING)
            .map_or(d.line_spacing, |v| v.clamp(1.0, 2.2)),
        soft_theme: p.parse::<bool>(PREF_SOFT).unwrap_or(d.soft_theme),
        side_panel: p.parse::<bool>(PREF_SIDE).unwrap_or(d.side_panel),
        side_toggled: Default::default(),
        to_terminal: Default::default(),
    }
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

/// Window of a detached tab: outer position (points, screen space; `None` lets the OS place it) and inner size.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Default)]
#[serde(default)]
pub struct TabWin {
    pub pos: Option<[f32; 2]>,
    pub size: [f32; 2],
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct SavedTab {
    pub cwd: String,
    pub kind: Kind,
    pub title: String,
    /// Id of the provider's own session (any provider; the name predates provider-owned sessions).
    pub claude_session_id: Option<String>,
    /// Provider id (`~/.aidp/config.json`); empty = Claude.
    pub provider: String,
    /// Set while the tab lives in its own OS window instead of the strip.
    pub detached: Option<TabWin>,
    /// Model and effort of a new session, from the provider's catalog; a resumed one keeps its own.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    /// Terminal or graphic view of a session tab.
    pub view: View,
    /// Daemon session the graphic view replays (a headless Studio/phone chat); never saved.
    #[serde(skip)]
    pub follow: Option<String>,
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
    /// Extra args of a Claude session, sent to the daemon with the request.
    #[serde(skip)]
    pub claude_args: String,
    pub open: Vec<SavedTab>,
}

impl Default for Saved {
    fn default() -> Self {
        Saved {
            layout: Layout::One,
            scrollback: 5000,
            claude_args: String::new(),
            open: Vec::new(),
        }
    }
}

pub struct TabInfo {
    pub tab_id: u64,
    pub session_id: Option<String>,
    pub title: String,
    pub provider: String,
    pub alive: bool,
    pub waiting: bool,
    pub active: bool,
}

struct Tab {
    id: u64,
    saved: SavedTab,
    pty: Option<Pty>,
    remote_id: Option<String>,
    err: Option<String>,
    /// Waiting for the gateway to prepare the worktree: (daemon action id, click time).
    wait: Option<(String, std::time::Instant)>,
    /// Spawn time, until the first output is logged.
    spawned: Option<std::time::Instant>,
    win: WinState,
    /// Structured view of the session; while set there is no PTY and no daemon terminal.
    graphic: Option<GraphicSession>,
    /// View switch asked in `tab_body`, applied by `apply_toggles`.
    toggle: Option<View>,
    /// Waiting for the answer of « close the terminal, resume in graphic view ».
    ask_switch: bool,
    /// Graphic to terminal: raised once the daemon session is cancelled; the PTY resumes the id only then.
    closing: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
}

/// Runtime state of a detached tab's window (not saved).
#[derive(Default)]
struct WinState {
    /// Position already checked against the desktop (restored windows start unchecked).
    checked: bool,
    /// Title last sent to the OS window.
    title: String,
    /// Position and size the window opened with. The builder keeps them: a builder that follows the live size makes
    /// egui send it back to the OS each frame, which fights a resize or a move by hand.
    opened: Option<TabWin>,
}

/// What opening session `id` does: show its tab in the strip, or focus its window.
#[derive(Debug, PartialEq)]
enum Resume {
    Show(usize),
    Focus(usize),
}

fn resume(tabs: &[Tab], id: &str) -> Option<Resume> {
    let i = tabs
        .iter()
        .position(|t| t.saved.claude_session_id.as_deref() == Some(id))?;
    Some(if tabs[i].is_detached() {
        Resume::Focus(i)
    } else {
        Resume::Show(i)
    })
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DaemonTerm {
    pub id: String,
    pub title: String,
    pub cwd: String,
    pub kind: String,
    pub provider: String,
    pub provider_session_id: Option<String>,
    pub claude_session_id: Option<String>,
    pub alive: bool,
    pub exit_code: Option<i32>,
}

impl DaemonTerm {
    /// The provider session id: the neutral key, else an older daemon's `claudeSessionId`.
    fn session_id(&self) -> Option<&str> {
        self.provider_session_id
            .as_deref()
            .or(self.claude_session_id.as_deref())
    }
}

const NO_DAEMON: &str = "daemon injoignable : une session de fournisseur ne démarre que par le daemon (shell local seulement)";

/// Body of `POST /terminals` for a provider tab: the daemon asks the provider for the command. A known
/// session id is resumed, none starts a new session. `extra_args` are appended by the daemon to the
/// provider's command.
fn session_body(saved: &SavedTab, extra_args: &str) -> serde_json::Value {
    let provider = if saved.provider.is_empty() {
        "claude"
    } else {
        &saved.provider
    };
    let extra: Vec<&str> = extra_args.split_whitespace().collect();
    let new_session = saved.claude_session_id.is_none();
    serde_json::json!({
        "cwd": saved.cwd,
        "title": saved.title,
        "kind": "claude",
        "provider": provider,
        "providerSessionId": saved.claude_session_id,
        "resume": saved.claude_session_id.is_some(),
        "args": extra,
        "model": saved.model.as_ref().filter(|_| new_session),
        "effort": saved.effort.as_ref().filter(|_| new_session),
        "env": pty::child_env(Default::default()),
        "cols": 100,
        "rows": 30,
    })
}

impl Tab {
    /// Placeholder while a tab is moved out of the list.
    fn blank() -> Self {
        Tab {
            id: 0,
            saved: SavedTab::default(),
            pty: None,
            remote_id: None,
            err: None,
            wait: None,
            spawned: None,
            win: WinState::default(),
            graphic: None,
            toggle: None,
            ask_switch: false,
            closing: None,
        }
    }
    fn is_detached(&self) -> bool {
        self.saved.detached.is_some()
    }
    /// The terminal (`pty`) stays in the tab; only the place it is drawn changes.
    fn detach(&mut self, w: TabWin) {
        self.saved.detached = Some(w);
        self.win = WinState {
            checked: true,
            ..Default::default()
        };
    }
    fn attach(&mut self) {
        self.saved.detached = None;
        self.win = WinState::default();
    }
    fn alive(&self) -> bool {
        self.graphic.is_some()
            || self
                .pty
                .as_ref()
                .is_some_and(|p| p.meta.lock().is_ok_and(|m| m.exit.is_none() && !m.dead))
    }
    /// Closing needs a confirmation: a live process, or a graphic agent mid-turn.
    fn needs_confirm(&self) -> bool {
        self.graphic
            .as_ref()
            .map_or_else(|| self.alive(), GraphicSession::is_busy)
    }
    fn exit(&self) -> Option<i32> {
        self.pty
            .as_ref()
            .and_then(|p| p.meta.lock().ok().and_then(|m| m.exit))
    }
    fn dead(&self) -> bool {
        self.wait.is_none()
            && self.closing.is_none()
            && self.graphic.is_none()
            && (self.pty.is_none()
                || self
                    .pty
                    .as_ref()
                    .is_some_and(|p| p.meta.lock().is_ok_and(|m| m.dead || m.exit.is_some())))
    }
}

/// Where a tab waiting for its worktree stands.
#[derive(Debug, PartialEq)]
enum Prep {
    Waiting,
    Ready(String),
    Failed(String),
}

/// `state` of the daemon action, `path` of its answer (read once it is done).
fn prep(state: &ActionState, path: Option<&str>) -> Prep {
    match state {
        ActionState::Done => match path {
            Some(p) => Prep::Ready(p.strip_prefix(r"\\?\").unwrap_or(p).into()),
            None => Prep::Failed("réponse sans chemin de worktree".into()),
        },
        ActionState::Failed(e) => Prep::Failed(e.to_string()),
        // The action was forgotten (`Actions::gc`, tab hidden for over a minute): never wait forever.
        ActionState::Idle => {
            Prep::Failed("réponse du gateway perdue, relancer depuis le ticket".into())
        }
        ActionState::Pending => Prep::Waiting,
    }
}

pub struct TerminalPage {
    slot: u32,
    /// Settings last written to the prefs (several terminal panes must not overwrite each other every frame).
    synced: Option<(Layout, usize, String)>,
    cfg: Saved,
    tabs: Vec<Tab>,
    next: u64,
    active: u64,
    grab: bool,
    /// Last result of a voice setup (text, is an error), shown beside the voice button.
    voice_note: Option<(String, bool)>,
    inited: bool,
    project: Option<String>,
    rename: Option<(u64, String)>,
    confirm_close: Option<u64>,
    /// Hosted by the Sessions page: its daemon terminals are provider sessions, the others shells.
    embedded: bool,
    /// Providers offered by the picker, and the selected id.
    providers: Vec<provider::Provider>,
    provider: String,
    /// Model and effort of the next new provider tab only (none: the CLI's default).
    model: Option<String>,
    effort: Option<String>,
    last_client: Option<crate::api::client::Client>,
    closed_remote: std::collections::HashSet<String>,
    /// Strip tab being dragged, and the last pointer position of the drag (screen space).
    drag: Option<u64>,
    drag_at: Option<Pos2>,
    /// Size of the terminal area last drawn: the size of a new detached window.
    area: Vec2,
    /// Detached tab whose window must come to the front.
    focus_win: Option<u64>,
    /// Detached windows saved by an earlier run, waiting for their daemon terminal (`PREF_DETACHED`).
    restore: Vec<SavedTab>,
    saved_win: String,
    /// View of new tabs, read from the prefs each frame.
    default_view: View,
}

const PREF_DETACHED: &str = "sessions/detached";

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
            voice_note: None,
            inited: false,
            project: None,
            rename: None,
            confirm_close: None,
            embedded: false,
            providers: provider::fallback(),
            provider: "claude".into(),
            model: None,
            effort: None,
            last_client: None,
            closed_remote: Default::default(),
            drag: None,
            drag_at: None,
            area: vec2(900.0, 600.0),
            focus_win: None,
            restore: Vec::new(),
            saved_win: String::new(),
            default_view: View::Terminal,
        }
    }

    /// Terminal host of the Sessions page (one visible terminal; the others keep running).
    pub fn embedded() -> Self {
        let mut t = Self::new(u32::MAX);
        t.embedded = true;
        t
    }

    /// Claude session ids with a live process.
    pub fn running_ids(&self) -> std::collections::HashSet<String> {
        self.tabs
            .iter()
            .filter(|t| t.alive())
            .filter_map(|t| t.saved.claude_session_id.clone())
            .collect()
    }

    /// Claude tabs as (session id, title, process alive).
    #[allow(dead_code)]
    pub fn claude_tabs(&self) -> Vec<(String, String, bool)> {
        self.tabs
            .iter()
            .filter_map(|t| {
                Some((
                    t.saved.claude_session_id.clone()?,
                    t.saved.title.clone(),
                    t.alive(),
                ))
            })
            .collect()
    }

    /// All open tabs (Claude, Gemini, Free LLM, Shell, pending worktree).
    pub fn tab_infos(&self) -> Vec<TabInfo> {
        self.tabs
            .iter()
            .map(|t| TabInfo {
                tab_id: t.id,
                session_id: t.saved.claude_session_id.clone(),
                title: t.saved.title.clone(),
                provider: t.saved.provider.clone(),
                alive: t.alive(),
                waiting: t.wait.is_some(),
                active: t.id == self.active,
            })
            .collect()
    }

    /// Exit codes of dead Claude tabs, keyed by `claude_session_id`.
    pub fn tab_exits(&self) -> std::collections::HashMap<String, Option<i32>> {
        self.tabs
            .iter()
            .filter(|t| t.dead())
            .filter_map(|t| Some((t.saved.claude_session_id.clone()?, t.exit())))
            .collect()
    }

    pub fn layout(&self) -> Layout {
        self.cfg.layout
    }

    pub fn set_layout(&mut self, l: Layout) {
        self.cfg.layout = l;
    }

    /// Background tick: polls pending worktrees and PTY state even when the tab is hidden.
    pub fn tick(&mut self, cx: &mut Cx) {
        self.last_client = Some(cx.client.clone());
        if let Some(v) = cx
            .get::<ProvidersView>(&keys::settings("providers"), "/settings/providers")
            .data
        {
            self.providers = provider::from_view(&v);
        }
        self.refresh_prefs(cx);
        if self.inited || !self.tabs.is_empty() {
            self.poll(cx);
            self.show_detached(cx);
        }
    }

    /// Moves all live or waiting tabs from `other` into `self` so closing a pane never kills a running session.
    pub fn absorb_live_from(&mut self, other: &mut TerminalPage) {
        let mut kept = Vec::with_capacity(other.tabs.len());
        for mut t in other.tabs.drain(..) {
            if t.alive() || t.wait.is_some() {
                t.id = self.next;
                self.next += 1;
                self.active = t.id;
                kept.push(t);
            }
        }
        self.tabs.extend(kept);
    }

    /// Focuses tab `tab_id` (restarting it if its process ended).
    pub fn activate_tab(&mut self, ctx: &egui::Context, tab_id: u64) -> bool {
        let Some(i) = self.tabs.iter().position(|t| t.id == tab_id) else {
            return false;
        };
        if self.tabs[i].dead() {
            let mut t = self.tabs.remove(i);
            self.spawn(ctx, &mut t);
            self.tabs.insert(i, t);
        }
        self.show_tab(i);
        true
    }

    /// Brings tab `i` forward: its window when detached, else the strip.
    fn show_tab(&mut self, i: usize) {
        let id = self.tabs[i].id;
        if self.tabs[i].is_detached() {
            self.focus_win = Some(id);
        } else {
            self.active = id;
            self.grab = true;
        }
    }

    /// Closes tab `tab_id` (after confirmation when its process is alive).
    pub fn request_close_tab(&mut self, tab_id: u64) {
        if self
            .tabs
            .iter()
            .any(|t| t.id == tab_id && t.needs_confirm())
        {
            self.confirm_close = Some(tab_id);
        } else {
            self.close(tab_id);
        }
    }

    /// Shows the tab already holding session `id` (restarting it if its process ended), or focuses its window
    /// when detached; false when none.
    pub fn activate_resume(&mut self, ctx: &egui::Context, id: &str) -> bool {
        let Some(Resume::Show(i) | Resume::Focus(i)) = resume(&self.tabs, id) else {
            return false;
        };
        if self.tabs[i].dead() {
            let mut t = self.tabs.remove(i);
            self.spawn(ctx, &mut t);
            self.tabs.insert(i, t);
        }
        self.show_tab(i);
        true
    }

    pub fn has_tabs(&self) -> bool {
        !self.tabs.is_empty()
    }

    /// Closes the shown tab (after a confirmation when its process is alive).
    pub fn close_active(&mut self) {
        let id = self.active;
        if self.tabs.iter().any(|t| t.id == id && t.needs_confirm()) {
            self.confirm_close = Some(id);
        } else {
            self.close(id);
        }
    }

    /// What the embedded host draws: tab strip (when tabs exist) + split/single panes + close confirm.
    pub fn show_embedded(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        self.init(cx);
        self.refresh_prefs(cx);
        self.sync_remote_tabs(cx);
        self.poll(cx);
        self.sync_prefs(cx);
        if !self.tabs.is_empty() {
            self.tab_strip(ui, cx);
            self.track_drag(ui.ctx());
        }
        self.panes(ui, cx);
        if !self.confirm_detached() {
            self.confirm(cx.ctx);
        }
        self.apply_toggles(cx.ctx);
    }

    fn refresh_prefs(&mut self, cx: &mut Cx) {
        let p = cx.prefs();
        self.default_view = View::from_pref(p.get(PREF_VIEW));
    }

    /// Applies the view switches asked in `tab_body`. Terminal to graphic kills the daemon terminal (same
    /// call as closing the tab) before the structured session resumes the id: never two processes on one session.
    /// Graphic to terminal hands the session id back and resumes the PTY.
    fn apply_toggles(&mut self, ctx: &egui::Context) {
        for i in 0..self.tabs.len() {
            if let Some(f) = self.tabs[i].closing.clone() {
                if !f.load(std::sync::atomic::Ordering::Acquire) {
                    ctx.request_repaint_after(std::time::Duration::from_millis(100));
                    continue;
                }
                let mut t = std::mem::replace(&mut self.tabs[i], Tab::blank());
                t.closing = None;
                self.spawn(ctx, &mut t);
                self.tabs[i] = t;
                continue;
            }
            let Some(v) = self.tabs[i].toggle.take() else {
                continue;
            };
            let mut t = std::mem::replace(&mut self.tabs[i], Tab::blank());
            match v {
                View::Graphic => {
                    // A terminal we cannot delete must stay: never two processes on one session.
                    if t.pty.is_some() && (t.remote_id.is_none() || self.last_client.is_none()) {
                        t.err = Some(NO_DAEMON.into());
                    } else {
                        let gate = t.remote_id.take().map(|rid| self.kill_remote(rid));
                        (t.pty, t.spawned) = (None, None);
                        t.saved.view = View::Graphic;
                        self.start_graphic(ctx, &mut t, gate);
                    }
                }
                View::Terminal => {
                    t.saved.view = View::Terminal;
                    t.saved.follow = None;
                    if let Some(mut g) = t.graphic.take() {
                        if let Some(id) = g.provider_session_id() {
                            t.saved.claude_session_id = Some(id);
                        }
                        t.closing = Some(g.stop());
                    } else {
                        self.spawn(ctx, &mut t);
                    }
                }
            }
            self.tabs[i] = t;
        }
    }

    /// Deletes the daemon terminal `rid` and keeps it from being re-attached. The flag rises once the DELETE
    /// is answered (at once without a daemon).
    fn kill_remote(&mut self, rid: String) -> std::sync::Arc<std::sync::atomic::AtomicBool> {
        let done = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let Some(client) = self.last_client.clone() else {
            done.store(true, std::sync::atomic::Ordering::Release);
            return done;
        };
        self.closed_remote.insert(rid.clone());
        let d = done.clone();
        std::thread::spawn(move || {
            let _ = client.send::<serde_json::Value>(
                crate::api::client::Method::Delete,
                &format!("/terminals/{rid}"),
                None,
            );
            d.store(true, std::sync::atomic::Ordering::Release);
        });
        done
    }

    fn start_graphic(
        &self,
        ctx: &egui::Context,
        t: &mut Tab,
        gate: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    ) {
        let Some(client) = self.last_client.clone() else {
            t.err = Some(NO_DAEMON.into());
            return;
        };
        t.graphic = Some(GraphicSession::new(
            client,
            ctx.clone(),
            GraphicStart {
                cwd: t.saved.cwd.clone(),
                provider: t.saved.provider.clone(),
                provider_session_id: t.saved.claude_session_id.clone(),
                model: t.saved.model.clone(),
                effort: t.saved.effort.clone(),
                title: t.saved.title.clone(),
                follow: t.saved.follow.clone(),
                gate,
            },
        ));
        t.err = None;
    }

    /// Reattaches to live daemon-hosted terminals so closing AIDP Desk never loses running sessions.
    pub fn sync_remote_tabs(&mut self, cx: &mut Cx) {
        self.last_client = Some(cx.client.clone());
        let q = cx
            .store
            .get_with::<List<DaemonTerm>>("terminals/list", |c| {
                match c.get::<List<DaemonTerm>>("/terminals") {
                    Err(e) if e.is_not_found() => Ok(List::default()),
                    r => r,
                }
            });
        let Some(list) = q.data.as_deref() else {
            return;
        };
        for dt in &list.0 {
            if !dt.alive || self.closed_remote.contains(&dt.id) {
                continue;
            }
            let session = dt.kind != "shell";
            let belongs = session == self.embedded;
            if !belongs
                || self
                    .tabs
                    .iter()
                    .any(|t| t.remote_id.as_deref() == Some(&dt.id))
            {
                continue;
            }
            let kind = if session { Kind::Claude } else { Kind::Shell };
            let pty = Pty::attach_remote(
                cx.ctx,
                cx.client.clone(),
                dt.id.clone(),
                self.cfg.scrollback,
            );
            let id = self.next;
            self.next += 1;
            let sid: Option<String> = dt.session_id().map(Into::into);
            let detached = sid
                .as_ref()
                .and_then(|s| {
                    self.restore
                        .iter()
                        .position(|r| r.claude_session_id.as_ref() == Some(s))
                })
                .and_then(|i| self.restore.remove(i).detached);
            self.tabs.push(Tab {
                id,
                saved: SavedTab {
                    cwd: dt.cwd.clone(),
                    kind,
                    title: dt.title.clone(),
                    claude_session_id: sid,
                    provider: dt.provider.clone(),
                    detached,
                    ..SavedTab::default()
                },
                pty: Some(pty),
                remote_id: Some(dt.id.clone()),
                err: None,
                wait: None,
                spawned: None,
                win: WinState::default(),
                graphic: None,
                toggle: None,
                ask_switch: false,
                closing: None,
            });
            if self.active == 0 && detached.is_none() {
                self.active = id;
            }
        }
        // Graphic tabs have no daemon terminal: put them back from the saved list.
        if self.embedded {
            let (graphic, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut self.restore)
                .into_iter()
                .partition(|r| r.view == View::Graphic);
            self.restore = rest;
            for saved in graphic {
                let mut t = Tab {
                    id: self.next,
                    saved,
                    ..Tab::blank()
                };
                self.next += 1;
                self.spawn(cx.ctx, &mut t);
                if self.active == 0 && !t.is_detached() {
                    self.active = t.id;
                }
                self.tabs.push(t);
            }
        }
        // Saved windows of sessions that no longer run are forgotten.
        self.restore.retain(|r| {
            list.0
                .iter()
                .any(|dt| dt.alive && dt.session_id() == r.claude_session_id.as_deref())
        });
    }
}

impl Default for TerminalPage {
    fn default() -> Self {
        Self::new(0)
    }
}

impl TerminalPage {
    /// Provider ids offered, with whether their CLI is installed.
    pub fn provider_choices(&self) -> Vec<(String, bool)> {
        self.providers
            .iter()
            .map(|p| (p.id.clone(), p.found))
            .collect()
    }

    /// Selects the provider of the next new tab.
    pub fn select_provider(&mut self, id: &str) -> Result<(), String> {
        if !self.providers.iter().any(|p| p.id == id) {
            return Err(format!("fournisseur inconnu : {id}"));
        }
        self.provider = id.into();
        Ok(())
    }

    /// Sets the model and effort of the next new provider tab; the tab after it starts from the default again.
    pub fn select_model(&mut self, model: Option<String>, effort: Option<String>) {
        self.model = model;
        self.effort = effort;
    }

    /// Tab of a new session for the selected provider (`claude` keeps the plain title).
    fn new_saved(&mut self, cwd: &str, title: &str) -> SavedTab {
        let p = self.provider.clone();
        let claude = p == "claude";
        SavedTab {
            cwd: cwd.into(),
            kind: Kind::Claude,
            title: if claude {
                title.into()
            } else {
                format!("{p} · {title}")
            },
            claude_session_id: None,
            provider: if claude { String::new() } else { p },
            detached: None,
            model: self.model.take(),
            effort: self.effort.take(),
            view: self.default_view,
            follow: None,
        }
    }

    pub fn open_new(&mut self, ctx: &egui::Context, cwd: &str, title: &str) {
        let saved = self.new_saved(cwd, title);
        self.open(ctx, saved);
    }

    /// Resumes session `session_id` of `provider` (empty = Claude); the daemon builds the command.
    pub fn open_resume(
        &mut self,
        ctx: &egui::Context,
        cwd: &str,
        provider: &str,
        session_id: &str,
        title: &str,
    ) {
        self.open(
            ctx,
            SavedTab {
                cwd: cwd.into(),
                kind: Kind::Claude,
                title: title.into(),
                claude_session_id: Some(session_id.into()),
                provider: if provider == "claude" { "" } else { provider }.into(),
                detached: None,
                view: self.default_view,
                ..SavedTab::default()
            },
        );
    }

    /// Opens the graphic view of a headless chat: it replays daemon session `daemon`.
    pub fn open_follow(
        &mut self,
        ctx: &egui::Context,
        cwd: &str,
        provider: &str,
        session_id: &str,
        daemon: &str,
        title: &str,
    ) {
        self.open(
            ctx,
            SavedTab {
                cwd: cwd.into(),
                kind: Kind::Claude,
                title: title.into(),
                claude_session_id: Some(session_id.into()),
                provider: if provider == "claude" { "" } else { provider }.into(),
                view: View::Graphic,
                follow: Some(daemon.into()),
                ..SavedTab::default()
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
                provider: String::new(),
                detached: None,
                ..SavedTab::default()
            },
        );
    }

    fn open(&mut self, ctx: &egui::Context, saved: SavedTab) {
        let mut t = Tab {
            id: self.next,
            saved,
            pty: None,
            remote_id: None,
            err: None,
            wait: None,
            spawned: None,
            win: WinState::default(),
            graphic: None,
            toggle: None,
            ask_switch: false,
            closing: None,
        };
        self.next += 1;
        self.spawn(ctx, &mut t);
        self.push_active(t);
    }

    /// A Claude tab shown at once, started by `poll` when the gateway has prepared the worktree.
    pub fn open_pending(&mut self, action: String, title: &str) {
        let t = Tab {
            id: self.next,
            saved: self.new_saved("", title),
            pty: None,
            remote_id: None,
            err: None,
            wait: Some((action, std::time::Instant::now())),
            spawned: None,
            win: WinState::default(),
            graphic: None,
            toggle: None,
            ask_switch: false,
            closing: None,
        };
        self.next += 1;
        self.push_active(t);
    }

    fn push_active(&mut self, t: Tab) {
        self.active = t.id;
        self.grab = true;
        self.tabs.push(t);
    }

    fn spawn(&mut self, ctx: &egui::Context, t: &mut Tab) {
        if t.saved.kind == Kind::Claude && t.saved.cwd.is_empty() {
            (t.pty, t.err) = (None, Some("pas de dossier de travail".into()));
            return;
        }
        let session = t.saved.kind == Kind::Claude;
        if session && t.saved.view == View::Graphic {
            self.start_graphic(ctx, t, None);
            return;
        }
        if let Some(client) = self.last_client.as_ref() {
            let body = if session {
                // The Claude args setting only fits a claude runner (an alias of it included).
                let id = if t.saved.provider.is_empty() {
                    "claude"
                } else {
                    &t.saved.provider
                };
                let claude = self.providers.iter().any(|p| p.id == id && p.claude);
                session_body(&t.saved, if claude { &self.cfg.claude_args } else { "" })
            } else {
                serde_json::json!({
                    "cwd": t.saved.cwd,
                    "title": t.saved.title,
                    "kind": "shell",
                    "provider": "",
                    "program": "powershell.exe",
                    "args": ["-NoLogo"],
                    "env": pty::child_env(Default::default()),
                    "cols": 100,
                    "rows": 30,
                })
            };
            match client.send::<DaemonTerm>(
                crate::api::client::Method::Post,
                "/terminals",
                Some(&body),
            ) {
                Ok(info) => {
                    // A new session learns its id from the daemon, so a restart of the tab resumes it.
                    if let Some(sid) = info.session_id() {
                        t.saved.claude_session_id = Some(sid.into());
                    }
                    t.remote_id = Some(info.id.clone());
                    t.pty = Some(Pty::attach_remote(
                        ctx,
                        client.clone(),
                        info.id,
                        self.cfg.scrollback,
                    ));
                    t.err = None;
                    t.spawned = Some(std::time::Instant::now());
                    return;
                }
                Err(e) if !e.is_not_found() && !e.is_unreachable() => {
                    (t.pty, t.err) = (None, Some(e.to_string()));
                    return;
                }
                Err(_) => {}
            }
        }
        if session {
            (t.pty, t.err) = (None, Some(NO_DAEMON.into()));
            return;
        }
        match Pty::spawn(
            ctx,
            &t.saved.cwd,
            "powershell.exe".into(),
            vec!["-NoLogo".into()],
            Default::default(),
            self.cfg.scrollback,
        ) {
            Ok(p) => {
                (t.pty, t.err) = (Some(p), None);
                t.spawned = Some(std::time::Instant::now());
            }
            Err(e) => (t.pty, t.err) = (None, Some(e.to_string())),
        }
    }

    fn close(&mut self, id: u64) {
        if let Some(pos) = self.tabs.iter().position(|t| t.id == id) {
            let mut gone = self.tabs.remove(pos);
            if let Some(mut g) = gone.graphic.take() {
                g.stop();
            }
            if let Some(rid) = gone.remote_id {
                self.kill_remote(rid);
            }
        }
        if self.active == id {
            self.active = self
                .tabs
                .iter()
                .rev()
                .find(|t| !t.is_detached())
                .map_or(0, |t| t.id);
            self.grab = true;
        }
    }

    fn layout_key(&self) -> String {
        "sessions/layout".into()
    }

    /// Settings live in `cx.prefs()`, written once per change.
    fn sync_prefs(&mut self, cx: &mut Cx) {
        let now = (
            self.cfg.layout,
            self.cfg.scrollback,
            self.cfg.claude_args.clone(),
        );
        if self.synced.as_ref() == Some(&now) {
            return;
        }
        let key = self.layout_key();
        let p = cx.prefs();
        p.set(&key, self.cfg.layout.id());
        p.set("terminal/scrollback", &now.1.to_string());
        p.set("terminal/claudeArgs", &now.2);
        self.synced = Some(now);
    }

    pub fn init(&mut self, cx: &mut Cx) {
        if !self.inited {
            self.inited = true;
            self.cfg = Saved::default();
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
            if let Some(a) = p.get("terminal/claudeArgs") {
                self.cfg.claude_args = a.into();
            }
            if let Some(d) = p.get(PREF_DETACHED) {
                self.restore = serde_json::from_str(d).unwrap_or_default();
                self.saved_win = d.into();
            }
        }
    }

    /// Opens what another page asked for (a `SessionRequest` queued in `Nav::pending_session`).
    /// Claude arguments and scrollback (prefs `terminal/*`, applied to new terminals).
    pub fn settings_ui(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.label("Arguments Claude");
            ui.add(egui::TextEdit::singleline(&mut self.cfg.claude_args).desired_width(200.0));
            ui.label("Historique (lignes)");
            ui.add(egui::DragValue::new(&mut self.cfg.scrollback).range(100..=100_000));
        });
        ui::muted(ui, "L'historique s'applique aux nouveaux terminaux.");
    }

    pub fn open_request(&mut self, cx: &mut Cx, r: SessionRequest) {
        match r {
            SessionRequest::Shell { input } => {
                let Some(cwd) = self.pick_cwd(cx) else {
                    return;
                };
                self.open_shell(cx.ctx, &cwd);
                if let (Some(i), Some(p)) = (input, self.tabs.last().and_then(|t| t.pty.as_ref())) {
                    p.write(i.into_bytes());
                }
            }
            SessionRequest::Resume {
                cwd,
                provider,
                id,
                title,
            } => {
                if !self.activate_resume(cx.ctx, &id) {
                    self.open_resume(cx.ctx, &cwd, &provider, &id, &title);
                }
            }
            SessionRequest::Follow {
                cwd,
                provider,
                id,
                daemon,
                title,
            } => {
                if !self.activate_resume(cx.ctx, &id) {
                    self.open_follow(cx.ctx, &cwd, &provider, &id, &daemon, &title);
                }
            }
            SessionRequest::ClaudePending { action, title } => self.open_pending(action, &title),
            SessionRequest::Tab(id) => {
                self.activate_tab(cx.ctx, id);
            }
            // Handled by the Sessions page, which owns the dialog.
            SessionRequest::New => {}
        }
    }

    /// Starts the tabs whose worktree is ready, fails the others; logs the two timings.
    fn poll(&mut self, cx: &mut Cx) {
        for i in 0..self.tabs.len() {
            if let Some(at) = self.tabs[i].spawned {
                let first = self.tabs[i]
                    .pty
                    .as_ref()
                    .and_then(|p| p.meta.lock().ok()?.first_out);
                if let Some(f) = first {
                    eprintln!(
                        "[terminal] « {} » premier affichage {} ms après le lancement",
                        self.tabs[i].saved.title,
                        f.saturating_duration_since(at).as_millis()
                    );
                    self.tabs[i].spawned = None;
                }
            }
            let Some((id, since)) = self.tabs[i].wait.clone() else {
                continue;
            };
            let state = cx.actions.state(&id);
            let path = (state == ActionState::Done)
                .then(|| cx.actions.take_result(&id))
                .flatten()
                .and_then(|r| r["path"].as_str().map(String::from));
            match prep(&state, path.as_deref()) {
                Prep::Waiting => cx
                    .ctx
                    .request_repaint_after(std::time::Duration::from_millis(100)),
                p => {
                    eprintln!(
                        "[terminal] « {} » réponse du gateway {} ms après le clic",
                        self.tabs[i].saved.title,
                        since.elapsed().as_millis()
                    );
                    let mut t = std::mem::replace(&mut self.tabs[i], Tab::blank());
                    t.wait = None;
                    match p {
                        Prep::Ready(cwd) => {
                            t.saved.cwd = cwd;
                            self.spawn(cx.ctx, &mut t);
                        }
                        Prep::Failed(e) => t.err = Some(e),
                        Prep::Waiting => {}
                    }
                    self.tabs[i] = t;
                }
            }
        }
    }

    /// Voice of the active tab's provider: a microphone that sends the CLI's own dictation key to the
    /// tab's PTY, or « Configurer la voix » while the provider says its one-time setup is missing.
    /// Nothing is shown for a tab whose provider declares no voice.
    pub fn voice_button(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        let Some(tab) = self
            .tabs
            .iter()
            .find(|t| t.id == self.active && t.pty.is_some() && t.alive())
        else {
            return;
        };
        let provider = tab.saved.provider.clone();
        let setup = format!("voice-setup:{provider}");
        match cx.action_state(&setup) {
            ActionState::Done => {
                let restart = cx
                    .actions
                    .take_result(&setup)
                    .is_some_and(|r| r["restartRequired"] == true);
                let note = if restart {
                    "Voix configurée : redémarrez la session pour l'appliquer."
                } else {
                    "Voix déjà configurée."
                };
                self.voice_note = Some((note.into(), false));
                cx.invalidate(&keys::settings("providers"));
            }
            ActionState::Failed(e) => self.voice_note = Some((e.to_string(), true)),
            _ => {}
        }
        let voice = cx
            .get::<ProvidersView>(&keys::settings("providers"), "/settings/providers")
            .data
            .and_then(|v| v.provider(&provider).and_then(|p| p.voice.clone()));
        if let Some(voice) = voice {
            if voice.setup_needed {
                if ui
                    .button("Configurer la voix")
                    .on_hover_text("Active la dictée native du CLI (fichiers de configuration du CLI, sauvegardés en .bak)")
                    .clicked()
                {
                    self.voice_note = None;
                    cx.post(&setup, &format!("/settings/providers/{provider}/voice-setup"), None, None);
                }
            } else if ui
                .button("🎤")
                .on_hover_text(format!("Dictée du CLI ({})", voice.key))
                .clicked()
            {
                let bytes = egui::Key::from_name(&voice.key)
                    .and_then(|k| pty::key_bytes(k, egui::Modifiers::NONE, false));
                let pty = self
                    .tabs
                    .iter()
                    .find(|t| t.id == self.active)
                    .and_then(|t| t.pty.as_ref());
                if let (Some(bytes), Some(pty)) = (bytes, pty) {
                    pty.write(bytes);
                    self.grab = true;
                }
            }
        }
        if let Some((text, failed)) = &self.voice_note {
            let tone = if *failed { Tone::Danger } else { Tone::Ok };
            ui.label(RichText::new(text).color(tone.color()));
        }
    }

    fn default_cwd(&self, cx: &mut Cx) -> String {
        let pid = self.project.clone().or_else(|| cx.project.clone());
        let projects = cx.get::<List<Project>>(keys::PROJECTS, "/projects");
        projects
            .data
            .as_deref()
            .and_then(|l| l.0.iter().find(|p| Some(&p.id) == pid.as_ref()))
            .or_else(|| projects.data.as_deref().and_then(|l| l.0.first()))
            .map_or_else(String::new, |p| p.path.clone())
    }

    fn pick_cwd(&self, cx: &mut Cx) -> Option<String> {
        let cwd = self.default_cwd(cx);
        if !cwd.is_empty() {
            return Some(cwd);
        }
        graphic::pick_folder("")
    }

    fn tab_strip(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        let th = theme::get();
        let cwd = self
            .tabs
            .iter()
            .find(|t| t.id == self.active && !t.saved.cwd.is_empty())
            .map(|t| t.saved.cwd.clone())
            .unwrap_or_else(|| self.default_cwd(cx));
        let mut close = None;
        let mut rename_done = None;
        let mut open = false;
        egui::ScrollArea::horizontal()
            .id_salt(("term_tabs", self.slot))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    for t in self.tabs.iter().filter(|t| !t.is_detached()) {
                        let tone = match (t.alive(), t.exit()) {
                            _ if t.wait.is_some() => Tone::Warn,
                            (true, _) => Tone::Ok,
                            (_, Some(0)) => Tone::Muted,
                            _ => Tone::Danger,
                        };
                        if let Some((id, buf)) = self.rename.as_mut().filter(|(id, _)| *id == t.id)
                        {
                            let r = ui.add(egui::TextEdit::singleline(buf).desired_width(120.0));
                            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                                rename_done = Some((*id, String::new()));
                            } else if r.lost_focus() {
                                rename_done = Some((*id, buf.clone()));
                            } else if !r.has_focus() {
                                r.request_focus();
                            }
                            continue;
                        }
                        let selected = self.active == t.id;
                        let font = egui::FontId::proportional(theme::SIZE_BODY);
                        let mut job = egui::text::LayoutJob::simple(
                            t.saved.title.clone(),
                            font.clone(),
                            th.ink,
                            TAB_TITLE_MAX,
                        );
                        job.wrap.max_rows = 1;
                        job.wrap.break_anywhere = true;
                        let tg = ui.fonts(|f| f.layout_job(job));
                        let tw = tg.size().x;
                        let (rect, r) = ui.allocate_exact_size(
                            egui::vec2(tw + 56.0, 30.0),
                            egui::Sense::click_and_drag(),
                        );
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
                        ui.painter().galley(
                            egui::pos2(rect.left() + 22.0, cy - tg.size().y / 2.0),
                            tg,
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
                        if r.drag_started_by(egui::PointerButton::Primary) && !xresp.hovered() {
                            self.drag = Some(t.id);
                        }
                        if r.double_clicked() {
                            self.rename = Some((t.id, t.saved.title.clone()));
                        }
                        r.on_hover_text(format!(
                            "{}\n{}\nDouble-clic : renommer. Glisser hors de la fenêtre : détacher",
                            t.saved.title, t.saved.cwd
                        ));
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
            if let Some(cwd) = Some(cwd)
                .filter(|c| !c.is_empty())
                .or_else(|| graphic::pick_folder(""))
            {
                self.open_shell(cx.ctx, &cwd);
            }
        }
        if let Some((id, name)) = rename_done {
            self.rename = None;
            if let (false, Some(t)) = (
                name.trim().is_empty(),
                self.tabs.iter_mut().find(|t| t.id == id),
            ) {
                t.saved.title = name.trim().into();
            }
        }
        if let Some(id) = close {
            if self.tabs.iter().any(|t| t.id == id && t.needs_confirm()) {
                self.confirm_close = Some(id);
            } else {
                self.close(id);
            }
        }
    }

    fn confirm(&mut self, ctx: &egui::Context) {
        let Some(id) = self.confirm_close else { return };
        self.answer_close(id, ask_close(ctx));
    }

    /// `Some(true)` closes tab `id`; any answer (Esc included) ends the question.
    fn answer_close(&mut self, id: u64, answer: Option<bool>) {
        if answer == Some(true) {
            self.close(id);
        }
        if answer.is_some() {
            self.confirm_close = None;
        }
    }

    fn panes(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        let full = ui.available_rect_before_wrap();
        self.area = full.size();
        // Detached tabs are drawn in their own window.
        let vis: Vec<usize> = (0..self.tabs.len())
            .filter(|&i| !self.tabs[i].is_detached())
            .collect();
        if vis.is_empty() {
            ui.allocate_rect(full, egui::Sense::hover());
            ui.vertical_centered(|ui| {
                ui.add_space(40.0);
                ui::muted(ui, "Aucun terminal. Ouvrez une session depuis le panneau « Sessions » ou « + Shell ».");
            });
            return;
        }
        ui.allocate_rect(full, egui::Sense::hover());
        let n = self.cfg.layout.n();
        let idx = vis
            .iter()
            .position(|&i| self.tabs[i].id == self.active)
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
        let rd = readability(cx.prefs());
        let mut act = None;
        let mut restart = None;
        for k in 0..n.min(vis.len() - first) {
            let rect = Rect::from_min_size(
                full.min
                    + Vec2::new(
                        (k % cols) as f32 * (cell.x + gap),
                        (k / cols) as f32 * (cell.y + gap),
                    ),
                cell,
            );
            let at = vis[first + k];
            let t = &mut self.tabs[at];
            let focused = t.id == self.active;
            let (clicked, relaunch) =
                tab_body(ui, cx.ctx, t, rect, focused, focused && self.grab, &rd);
            if clicked {
                act = Some(t.id);
            }
            if relaunch {
                restart = Some(at);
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
        save_side(cx.prefs(), &rd);
        if let Some(id) = act {
            self.active = id;
        }
        if let Some(i) = restart {
            self.restart(cx.ctx, i);
            self.grab = true;
        }
    }

    fn restart(&mut self, ctx: &egui::Context, i: usize) {
        let mut t = self.tabs.remove(i);
        self.spawn(ctx, &mut t);
        self.tabs.insert(i, t);
    }

    /// Follows a strip tab drag in screen space; released outside the main window, the tab leaves for its own window.
    fn track_drag(&mut self, ctx: &egui::Context) {
        let Some(id) = self.drag else { return };
        let (released, down) = ctx.input(|i| (i.pointer.any_released(), i.pointer.any_down()));
        if let Some(g) = crate::panes::screen_pos(ctx) {
            self.drag_at = Some(g);
        }
        if !released && down {
            ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
            return;
        }
        self.drag = None;
        let main = ctx.input(|i| i.viewport().inner_rect);
        if let (true, Some(g), Some(m)) = (released, self.drag_at, main) {
            if !m.contains(g) {
                self.detach(id, g);
            }
        }
    }

    /// Moves tab `id` into its own window at screen position `at`; its terminal is not restarted.
    fn detach(&mut self, id: u64, at: Pos2) {
        let size = self.area.max(vec2(380.0, 300.0));
        let Some(t) = self.tabs.iter_mut().find(|t| t.id == id) else {
            return;
        };
        t.detach(TabWin {
            pos: Some([at.x, at.y]),
            size: [size.x, size.y],
        });
        if self.active == id {
            self.active = self
                .tabs
                .iter()
                .find(|t| !t.is_detached())
                .map_or(0, |t| t.id);
            self.grab = true;
        }
    }

    /// Puts tab `id` back in the strip and shows it.
    fn reattach(&mut self, id: u64) {
        if let Some(t) = self.tabs.iter_mut().find(|t| t.id == id) {
            t.attach();
            self.active = id;
            self.grab = true;
        }
    }

    /// The close confirmation concerns a detached tab: `show_detached` asks it, whatever page is shown.
    fn confirm_detached(&self) -> bool {
        self.confirm_close
            .is_some_and(|id| self.tabs.iter().any(|t| t.id == id && t.is_detached()))
    }

    /// One OS window (egui viewport) per detached tab. The tab, its terminal included, stays in `self.tabs`: the same
    /// `Pty` is drawn there instead of in the strip, so nothing restarts and the scrollback is kept. The X of the window
    /// puts the tab back in the strip; without multi-viewport egui embeds the window, so it goes back at once.
    /// Runs from the background tick: windows live whether or not the Sessions page is shown.
    fn show_detached(&mut self, cx: &mut Cx) {
        let ctx = cx.ctx.clone();
        let focus = self.focus_win.take();
        let near = ctx
            .input(|i| i.viewport().inner_rect)
            .map(|r| r.min + vec2(40.0, 40.0));
        let (mut back, mut close, mut redo) = (Vec::new(), Vec::new(), Vec::new());
        let ask = self.confirm_close;
        let rd = readability(cx.prefs());
        let mut answer = None;
        for i in 0..self.tabs.len() {
            let t = &mut self.tabs[i];
            let Some(mut w) = t.saved.detached else {
                continue;
            };
            if !t.win.checked {
                t.win.checked = true;
                if w.pos.is_some_and(|p| {
                    !crate::panes::on_screen(pos2(p[0], p[1]), ctx.pixels_per_point())
                }) {
                    w.pos = near.map(|p| [p.x, p.y]);
                    t.saved.detached = Some(w);
                }
            }
            let w = *t.win.opened.get_or_insert(w);
            let title = t.saved.title.clone();
            let retitle = std::mem::replace(&mut t.win.title, title.clone()) != title;
            let mut b = egui::ViewportBuilder::default()
                .with_title(title.clone())
                .with_inner_size(w.size)
                .with_min_inner_size([320.0, 200.0]);
            if let Some(p) = w.pos {
                b = b.with_position(pos2(p[0], p[1]));
            }
            // Stable across tab ids (a pane absorbing tabs renumbers them): the daemon terminal, else the session.
            let key = t
                .remote_id
                .clone()
                .or_else(|| t.saved.claude_session_id.clone())
                .unwrap_or_else(|| format!("tab{}", t.id));
            let vid = egui::ViewportId::from_hash_of(("aidp-term", key));
            if focus == Some(t.id) {
                ctx.send_viewport_cmd_to(vid, egui::ViewportCommand::Focus);
            }
            let grab = retitle || focus == Some(t.id);
            ctx.show_viewport_immediate(vid, b, |ctx, class| {
                if class == egui::ViewportClass::Embedded {
                    back.push(t.id);
                    return;
                }
                let info = ctx.input(|i| i.viewport().clone());
                if info.close_requested() {
                    back.push(t.id);
                    return;
                }
                if let (Some(o), Some(r)) = (info.outer_rect, info.inner_rect) {
                    t.saved.detached = Some(TabWin {
                        pos: Some([o.min.x, o.min.y]),
                        size: [r.width(), r.height()],
                    });
                }
                if retitle {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
                }
                egui::CentralPanel::default()
                    .frame(egui::Frame::new().fill(theme::get().canvas))
                    .show(ctx, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&title).color(theme::get().ink_muted));
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui::ghost_button(ui, "Fermer la session").clicked() {
                                        close.push(t.id);
                                    }
                                },
                            );
                        });
                        let rect = ui.available_rect_before_wrap();
                        let (_, relaunch) = tab_body(ui, ctx, t, rect, true, grab, &rd);
                        if relaunch {
                            redo.push(t.id);
                        }
                        ui.advance_cursor_after_rect(rect);
                    });
                // The question appears in the window that asked it.
                if ask == Some(t.id) {
                    answer = Some((t.id, ask_close(ctx)));
                }
            });
        }
        save_side(cx.prefs(), &rd);
        for id in redo {
            if let Some(i) = self.tabs.iter().position(|t| t.id == id) {
                self.restart(&ctx, i);
            }
        }
        for id in close {
            self.request_close_tab(id);
        }
        for id in back {
            self.reattach(id);
        }
        if let Some((id, a)) = answer {
            self.answer_close(id, a);
        }
        self.apply_toggles(&ctx);
        self.persist(cx);
    }

    /// Detached windows of sessions, kept in the prefs so the next run puts them back where they were.
    fn persist(&mut self, cx: &mut Cx) {
        // `claude --resume` can fork a new id: keep the latest one of each graphic session.
        for t in &mut self.tabs {
            if let Some(id) = t
                .graphic
                .as_ref()
                .and_then(GraphicSession::provider_session_id)
            {
                t.saved.claude_session_id = Some(id);
            }
        }
        let list: Vec<&SavedTab> = self
            .tabs
            .iter()
            .map(|t| &t.saved)
            .filter(|s| {
                (s.detached.is_some() && s.claude_session_id.is_some()) || s.view == View::Graphic
            })
            .chain(self.restore.iter())
            .collect();
        let s = serde_json::to_string(&list).unwrap_or_default();
        if s != self.saved_win {
            cx.prefs().set(PREF_DETACHED, &s);
            self.saved_win = s;
        }
    }
}

/// The "close the terminal?" modal in `ctx`'s window: `Some(true)` to close, `Some(false)` to keep.
fn ask_close(ctx: &egui::Context) -> Option<bool> {
    let mut answer = None;
    let esc = ui::modal(ctx, "term_close", "Fermer le terminal ?", |ui| {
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
    answer.or(esc.then_some(false))
}

/// Draws tab `t` in `rect`: dead / error bar, worktree wait, terminal. Returns (clicked, relaunch asked).
fn tab_body(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    t: &mut Tab,
    rect: Rect,
    focused: bool,
    grab: bool,
    rd: &Readability,
) -> (bool, bool) {
    let mut rect = rect;
    if t.saved.kind == Kind::Claude && t.wait.is_none() && t.graphic.is_none() && !t.dead() {
        let bar = Rect::from_min_size(rect.min, Vec2::new(rect.width(), VIEW_BAR));
        rect.min.y += VIEW_BAR;
        view_bar(ui, bar, t);
    }
    if t.ask_switch {
        match ask_switch(ctx) {
            Some(true) => (t.ask_switch, t.toggle) = (false, Some(View::Graphic)),
            Some(false) => t.ask_switch = false,
            None => {}
        }
    }
    let mut body = rect;
    let mut relaunch = false;
    if t.dead() {
        let err_msg = t.err.as_ref().map(|e| format!("Échec du lancement : {e}"));
        let err_w = (rect.width() - 110.0).max(60.0);
        let bar_h = err_msg.as_ref().map_or(26.0, |m| {
            let g = ui.fonts(|f| {
                f.layout(
                    m.clone(),
                    egui::TextStyle::Body.resolve(ui.style()),
                    egui::Color32::WHITE,
                    err_w,
                )
            });
            (g.size().y + 8.0).max(26.0)
        });
        let bar = Rect::from_min_size(rect.min, Vec2::new(rect.width(), bar_h));
        body.min.y += bar_h;
        let mut b = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(bar)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        match (&t.err, t.exit()) {
            (Some(_), _) => {
                let msg = err_msg.as_deref().unwrap_or_default();
                b.scope(|b| {
                    b.set_max_width(err_w);
                    b.add(egui::Label::new(RichText::new(msg).color(Tone::Danger.color())).wrap());
                });
            }
            (_, Some(c)) => {
                let tone = if c == 0 { Tone::Muted } else { Tone::Danger };
                b.label("Terminé, ");
                if b.link(RichText::new(format!("code {c}")).color(tone.color()))
                    .on_hover_text("Copier")
                    .clicked()
                {
                    ctx.copy_text(format!("code {c}"));
                }
            }
            _ => {
                b.label("Terminé");
            }
        }
        if b.button("Relancer").clicked() {
            relaunch = true;
        }
    }
    ui.painter().rect_filled(body, 0.0, theme::get().canvas);
    if t.closing.is_some() {
        ui.scope_builder(egui::UiBuilder::new().max_rect(body), |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(body.height() / 3.0);
                ui.spinner();
                ui.label("Fermeture…");
            });
        });
    }
    if t.wait.is_some() {
        ui.scope_builder(egui::UiBuilder::new().max_rect(body), |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(body.height() / 3.0);
                ui.spinner();
                ui.label("Préparation du worktree…");
            });
        });
    }
    let mut clicked = false;
    if let Some(g) = t.graphic.as_mut() {
        ui.scope_builder(egui::UiBuilder::new().max_rect(body.shrink(8.0)), |ui| {
            g.ui(ui, rd)
        });
        if rd.to_terminal.take() && t.closing.is_none() {
            t.toggle = Some(View::Terminal);
        }
    }
    if let Some(p) = t.pty.as_mut() {
        clicked = p.show(ui, body.shrink(8.0), focused, grab);
    }
    (clicked, relaunch)
}

/// Height of the Terminal / Graphique switch row above a session.
const VIEW_BAR: f32 = 28.0;

/// The switch row: shows the view a click leads to. Graphic to terminal waits for the end of the agent's turn.
fn view_bar(ui: &mut egui::Ui, bar: Rect, t: &mut Tab) {
    let mut b = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(bar)
            .layout(egui::Layout::right_to_left(egui::Align::Center)),
    );
    let graphic = t.graphic.is_some();
    let busy = t.graphic.as_ref().is_some_and(GraphicSession::is_busy);
    let label = if graphic {
        format!("{} Terminal", egui_phosphor::regular::TERMINAL_WINDOW)
    } else {
        format!("{} Graphique", egui_phosphor::regular::CHAT_CIRCLE_TEXT)
    };
    // Not while the previous process is still being closed, nor with a terminal the daemon cannot delete.
    let idle = t.closing.is_none() && !(t.pty.is_some() && t.remote_id.is_none());
    let r = b
        .add_enabled(
            !busy && idle,
            egui::Button::new(theme::icon_job(
                &label,
                egui::TextFormat {
                    color: egui::Color32::PLACEHOLDER,
                    ..Default::default()
                },
            )),
        )
        .on_disabled_hover_text("Attends la fin du tour de l'agent");
    if r.clicked() {
        if graphic {
            t.toggle = Some(View::Terminal);
        } else if t.alive() {
            t.ask_switch = true;
        } else {
            t.toggle = Some(View::Graphic);
        }
    }
}

/// « Close the terminal, resume in graphic view? »: `Some(true)` to go on, `Some(false)` to keep the terminal.
fn ask_switch(ctx: &egui::Context) -> Option<bool> {
    let mut answer = None;
    let esc = ui::modal(ctx, "term_switch", "Passer en vue graphique ?", |ui| {
        ui.label("Le terminal sera fermé puis la session reprise en vue graphique.");
        ui.horizontal(|ui| {
            if ui.button("Continuer").clicked() {
                answer = Some(true);
            }
            if ui.button("Annuler").clicked() {
                answer = Some(false);
            }
        });
    });
    answer.or(esc.then_some(false))
}

/// Longest tab title before it is elided.
const TAB_TITLE_MAX: f32 = 180.0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_saved_tab_is_terminal() {
        let t: SavedTab = serde_json::from_str(r#"{"cwd":"D:/p","title":"t"}"#).unwrap();
        assert_eq!(t.view, View::Terminal);
        let g: SavedTab = serde_json::from_str(r#"{"view":"graphic"}"#).unwrap();
        assert_eq!(g.view, View::Graphic);
    }

    #[test]
    fn view_pref_parsing() {
        assert_eq!(View::from_pref(Some("graphic")), View::Graphic);
        assert_eq!(View::from_pref(Some("terminal")), View::Terminal);
        assert_eq!(View::from_pref(Some("junk")), View::Terminal);
        assert_eq!(View::from_pref(None), View::Terminal);
        assert_eq!(View::from_pref(Some(View::Graphic.pref())), View::Graphic);
    }

    #[test]
    fn readability_prefs_are_bounded() {
        let mut p = crate::config::Prefs::new(Default::default());
        let d = Readability::default();
        assert_eq!(readability(&p).font_size, d.font_size);
        p.set(PREF_FONT, "99");
        p.set(PREF_SPACING, "0.1");
        p.set(PREF_SOFT, "false");
        let r = readability(&p);
        assert_eq!(
            (r.font_size, r.line_spacing, r.soft_theme),
            (28.0, 1.0, false)
        );
    }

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
                    provider: String::new(),
                    detached: Some(TabWin {
                        pos: Some([10.0, 20.0]),
                        size: [800.0, 500.0],
                    }),
                    ..SavedTab::default()
                },
                SavedTab {
                    cwd: "D:/q".into(),
                    kind: Kind::Shell,
                    title: "Shell".into(),
                    claude_session_id: None,
                    provider: String::new(),
                    detached: None,
                    ..SavedTab::default()
                },
            ],
        };
        let back: Saved = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        // Settings live in `cx.prefs()`; only the open tabs go to the file.
        assert_eq!(back.open, s.open);
        let d: Saved = serde_json::from_str("{}").unwrap();
        assert_eq!((d.scrollback, d.layout), (5000, Layout::One));
    }

    #[test]
    fn resume_body_asks_the_daemon_for_the_command() {
        let tab = |provider: &str, id: Option<&str>| SavedTab {
            cwd: "D:/p".into(),
            kind: Kind::Claude,
            title: "t".into(),
            claude_session_id: id.map(Into::into),
            provider: provider.into(),
            detached: None,
            ..SavedTab::default()
        };
        let b = session_body(&tab("antigravity", Some("s-1")), "");
        assert_eq!(b["provider"], "antigravity");
        assert_eq!(b["providerSessionId"], "s-1");
        assert_eq!(b["resume"], true);
        assert_eq!(b["args"], serde_json::json!([]));
        assert!(b.get("program").is_none());
        let n = session_body(&tab("", None), " --x  --y ");
        assert_eq!(n["provider"], "claude");
        assert!(n["providerSessionId"].is_null());
        assert_eq!(n["resume"], false);
        assert_eq!(n["args"], serde_json::json!(["--x", "--y"]));
        let mut picked = tab("antigravity", None);
        picked.model = Some("gemini-4-neon".into());
        picked.effort = Some("low".into());
        let m = session_body(&picked, "");
        assert_eq!(m["model"], "gemini-4-neon");
        assert_eq!(m["effort"], "low");
        picked.claude_session_id = Some("s-2".into());
        let r = session_body(&picked, "");
        assert!(r["model"].is_null() && r["effort"].is_null());
    }

    fn tab(id: u64, session: &str) -> Tab {
        let mut t = Tab::blank();
        t.id = id;
        t.saved.claude_session_id = Some(session.into());
        t
    }

    const WIN: TabWin = TabWin {
        pos: Some([5.0, 6.0]),
        size: [700.0, 400.0],
    };

    #[test]
    fn detach_marks_the_tab_and_attach_restores_it() {
        let mut t = tab(1, "s");
        t.saved.title = "A".into();
        t.detach(WIN);
        assert!(t.is_detached());
        assert_eq!(t.saved.detached, Some(WIN));
        assert_eq!(t.saved.title, "A");
        t.attach();
        assert!(!t.is_detached());
    }

    #[test]
    fn opening_a_detached_session_focuses_its_window() {
        let mut tabs = vec![tab(1, "a"), tab(2, "b")];
        assert_eq!(resume(&tabs, "b"), Some(Resume::Show(1)));
        tabs[1].detach(WIN);
        assert_eq!(resume(&tabs, "b"), Some(Resume::Focus(1)));
        assert_eq!(resume(&tabs, "none"), None);
        tabs[1].attach();
        assert_eq!(resume(&tabs, "b"), Some(Resume::Show(1)));
    }

    #[test]
    fn saved_tabs_keep_their_window_and_old_files_load() {
        let mut s = tab(1, "s").saved;
        s.detached = Some(WIN);
        let back: SavedTab = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(back, s);
        let old: SavedTab =
            serde_json::from_str(r#"{"cwd":"D:/p","kind":"shell","title":"t"}"#).unwrap();
        assert_eq!(old.detached, None);
        assert_eq!(old.title, "t");
    }

    #[test]
    fn prep_transitions() {
        use crate::api::client::ApiError;
        assert_eq!(prep(&ActionState::Pending, None), Prep::Waiting);
        assert!(matches!(prep(&ActionState::Idle, None), Prep::Failed(_)));
        assert_eq!(
            prep(&ActionState::Done, Some(r"\\?\D:\wt\k")),
            Prep::Ready(r"D:\wt\k".into())
        );
        assert!(matches!(prep(&ActionState::Done, None), Prep::Failed(_)));
        assert_eq!(
            prep(&ActionState::Failed(ApiError::Unreachable), None),
            Prep::Failed("daemon injoignable".into())
        );
    }
}
