//! Terminal host of the Sessions page: Claude Code sessions in embedded PTYs (tabs, 1 / 2 / 2x2 split), sessions panel on the left.
//! Terminals stay alive across page switches; only the visible ones are drawn.
mod dictate;
mod provider;
mod pty;
pub(crate) mod sessions;

use crate::actions::ActionState;
use crate::api::keys;
use crate::api::types::{List, Project};
use crate::cx::Cx;
use crate::nav::SessionRequest;
use crate::theme;
use crate::ui::{self, Tone};
use egui::{Rect, RichText, Vec2};
use pty::Pty;
use serde::{Deserialize, Serialize};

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
    /// Provider id (`~/.aidp/config.json`); empty = Claude.
    pub provider: String,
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

pub struct TabInfo {
    pub tab_id: u64,
    pub session_id: Option<String>,
    pub title: String,
    pub provider: String,
    pub alive: bool,
    pub waiting: bool,
    pub exit: Option<i32>,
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
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DaemonTerm {
    pub id: String,
    pub title: String,
    pub cwd: String,
    pub kind: String,
    pub provider: String,
    pub claude_session_id: Option<String>,
    pub alive: bool,
    pub exit_code: Option<i32>,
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
        }
    }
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
        self.wait.is_none()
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
    synced: Option<(Layout, usize, String, String)>,
    cfg: Saved,
    tabs: Vec<Tab>,
    next: u64,
    active: u64,
    grab: bool,
    /// Frames to wait (focus must land on the terminal first) before sending Win+H; 0 = idle.
    dictate: u8,
    dictate_failed: bool,
    inited: bool,
    project: Option<String>,
    rename: Option<(u64, String)>,
    confirm_close: Option<u64>,
    /// Hosted by the Sessions page: the session ids are generated here and daemon terminals are Claude ones.
    embedded: bool,
    /// Ids handed to `claude --session-id` that never ran yet (the next spawn creates them, later ones resume).
    fresh: std::collections::HashSet<String>,
    /// Providers offered by the picker, and the selected id.
    providers: Vec<provider::Provider>,
    provider: String,
    last_client: Option<crate::api::client::Client>,
    closed_remote: std::collections::HashSet<String>,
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
            dictate: 0,
            dictate_failed: false,
            inited: false,
            project: None,
            rename: None,
            confirm_close: None,
            embedded: false,
            fresh: Default::default(),
            providers: provider::list(),
            provider: "claude".into(),
            last_client: None,
            closed_remote: Default::default(),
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
                exit: t.exit(),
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
        if self.inited || !self.tabs.is_empty() {
            self.poll(cx);
        }
    }

    /// Moves all live or waiting tabs from `other` into `self` so closing a pane never kills a running session.
    pub fn absorb_live_from(&mut self, other: &mut TerminalPage) {
        let mut kept = Vec::with_capacity(other.tabs.len());
        for mut t in other.tabs.drain(..) {
            if t.alive() || t.wait.is_some() {
                if let Some(id) = &t.saved.claude_session_id {
                    if other.fresh.remove(id) {
                        self.fresh.insert(id.clone());
                    }
                }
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
        self.active = tab_id;
        self.grab = true;
        true
    }

    /// Closes tab `tab_id` (after confirmation when its process is alive).
    pub fn request_close_tab(&mut self, tab_id: u64) {
        if self.tabs.iter().any(|t| t.id == tab_id && t.alive()) {
            self.confirm_close = Some(tab_id);
        } else {
            self.close(tab_id);
        }
    }

    /// Shows the tab already holding session `id` (restarting it if its process ended); false when none.
    pub fn activate_resume(&mut self, ctx: &egui::Context, id: &str) -> bool {
        let Some(i) = self
            .tabs
            .iter()
            .position(|t| t.saved.claude_session_id.as_deref() == Some(id))
        else {
            return false;
        };
        if self.tabs[i].dead() {
            let mut t = self.tabs.remove(i);
            self.spawn(ctx, &mut t);
            self.tabs.insert(i, t);
        }
        self.active = self.tabs[i].id;
        self.grab = true;
        true
    }

    pub fn has_tabs(&self) -> bool {
        !self.tabs.is_empty()
    }

    /// Closes the shown tab (after a confirmation when its process is alive).
    pub fn close_active(&mut self) {
        let id = self.active;
        if self.tabs.iter().any(|t| t.id == id && t.alive()) {
            self.confirm_close = Some(id);
        } else {
            self.close(id);
        }
    }

    /// What the embedded host draws: tab strip (when tabs exist) + split/single panes + close confirm.
    pub fn show_embedded(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        self.init(cx);
        self.sync_remote_tabs(cx);
        self.poll(cx);
        self.sync_prefs(cx);
        if !self.tabs.is_empty() {
            self.tab_strip(ui, cx);
        }
        self.panes(ui, cx);
        self.confirm(cx);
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
            let belongs = if self.embedded {
                dt.kind == "claude"
            } else {
                dt.kind != "claude"
            };
            if !belongs
                || self
                    .tabs
                    .iter()
                    .any(|t| t.remote_id.as_deref() == Some(&dt.id))
            {
                continue;
            }
            let kind = if dt.kind == "claude" {
                Kind::Claude
            } else {
                Kind::Shell
            };
            let pty = Pty::attach_remote(
                cx.ctx,
                cx.client.clone(),
                dt.id.clone(),
                self.cfg.scrollback,
            );
            let id = self.next;
            self.next += 1;
            self.tabs.push(Tab {
                id,
                saved: SavedTab {
                    cwd: dt.cwd.clone(),
                    kind,
                    title: dt.title.clone(),
                    claude_session_id: dt.claude_session_id.clone(),
                    provider: dt.provider.clone(),
                },
                pty: Some(pty),
                remote_id: Some(dt.id.clone()),
                err: None,
                wait: None,
                spawned: None,
            });
            if self.active == 0 {
                self.active = id;
            }
        }
    }

    /// Launches the active session or shell in an independent OS terminal window (`wt.exe` / PowerShell).
    pub fn open_active_external(&self, cx: &mut Cx) {
        let active = self.tabs.iter().find(|t| t.id == self.active);
        let cwd = active
            .map(|t| t.saved.cwd.clone())
            .filter(|c| !c.is_empty())
            .unwrap_or_else(|| self.default_cwd(cx));
        let cmd = active.and_then(|t| match t.saved.kind {
            Kind::Shell => None,
            Kind::Claude => {
                let want = if t.saved.provider.is_empty() {
                    "claude"
                } else {
                    &t.saved.provider
                };
                let p = self.providers.iter().find(|p| p.id == want)?;
                let line = p.line(
                    &self.cfg.claude_cmd,
                    &self.cfg.claude_args,
                    t.saved.claude_session_id.as_deref(),
                    false,
                );
                Some(line)
            }
        });
        if let Err(e) = pty::spawn_external(&cwd, cmd.as_deref()) {
            cx.toasts.err(&format!("Terminal externe impossible : {e}"));
        }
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
            .map(|p| (p.id.clone(), p.found()))
            .collect()
    }

    /// Selects the provider of the next new tab; the error says which secret variable is missing.
    pub fn select_provider(&mut self, id: &str) -> Result<(), String> {
        let p = self
            .providers
            .iter()
            .find(|p| p.id == id)
            .ok_or_else(|| format!("fournisseur inconnu : {id}"))?;
        p.resolved_env()?;
        self.provider = id.into();
        Ok(())
    }

    /// Tab of a new session for the selected provider (`claude` keeps the plain title).
    fn new_saved(&mut self, cwd: &str, title: &str) -> SavedTab {
        let p = self.provider.clone();
        let claude = p == "claude";
        let runner_claude = self
            .providers
            .iter()
            .any(|x| x.id == p && x.runner == provider::Runner::Claude);
        SavedTab {
            cwd: cwd.into(),
            kind: Kind::Claude,
            title: if claude {
                title.into()
            } else {
                format!("{p} · {title}")
            },
            claude_session_id: if runner_claude { self.new_id() } else { None },
            provider: if claude { String::new() } else { p },
        }
    }

    pub fn open_new(&mut self, ctx: &egui::Context, cwd: &str, title: &str) {
        let saved = self.new_saved(cwd, title);
        self.open(ctx, saved);
    }

    /// Embedded host only: a random v4 uuid for `claude --session-id`, so the tab is known before the gateway lists it.
    fn new_id(&mut self) -> Option<String> {
        use std::hash::{BuildHasher, Hasher};
        if !self.embedded {
            return None;
        }
        let mut b = [0u8; 16];
        for c in b.chunks_mut(8) {
            let mut h = std::collections::hash_map::RandomState::new().build_hasher();
            h.write_u128(self.next as u128);
            c.copy_from_slice(&h.finish().to_le_bytes());
        }
        b[6] = b[6] & 0x0f | 0x40;
        b[8] = b[8] & 0x3f | 0x80;
        let h: String = b.iter().map(|x| format!("{x:02x}")).collect();
        let id = format!(
            "{}-{}-{}-{}-{}",
            &h[..8],
            &h[8..12],
            &h[12..16],
            &h[16..20],
            &h[20..]
        );
        self.fresh.insert(id.clone());
        Some(id)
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
                provider: String::new(),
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
        let mut env = Default::default();
        let args = match t.saved.kind {
            Kind::Shell => vec!["-NoLogo".to_string()],
            Kind::Claude => {
                let id = t.saved.claude_session_id.as_deref();
                let fresh = id.is_some_and(|i| self.fresh.remove(i));
                let want = if t.saved.provider.is_empty() {
                    "claude"
                } else {
                    &t.saved.provider
                };
                let Some(p) = self.providers.iter().find(|p| p.id == want) else {
                    (t.pty, t.err) = (None, Some(format!("fournisseur inconnu : {want}")));
                    return;
                };
                match p.resolved_env() {
                    Ok(e) => env = e,
                    Err(e) => {
                        (t.pty, t.err) = (None, Some(e));
                        return;
                    }
                }
                vec![
                    "-NoLogo".into(),
                    "-Command".into(),
                    p.line(&self.cfg.claude_cmd, &self.cfg.claude_args, id, fresh),
                ]
            }
        };
        if let Some(client) = self.last_client.as_ref() {
            let kind = match t.saved.kind {
                Kind::Claude => "claude",
                Kind::Shell => "shell",
            };
            let body = serde_json::json!({
                "cwd": t.saved.cwd,
                "title": t.saved.title,
                "kind": kind,
                "provider": t.saved.provider,
                "claudeSessionId": t.saved.claude_session_id,
                "program": "powershell.exe",
                "args": args,
                "env": pty::child_env(env.clone()),
                "cols": 100,
                "rows": 30,
            });
            match client.send::<DaemonTerm>(
                crate::api::client::Method::Post,
                "/terminals",
                Some(&body),
            ) {
                Ok(info) => {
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
        match Pty::spawn(
            ctx,
            &t.saved.cwd,
            "powershell.exe".into(),
            args,
            env,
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
            let gone = self.tabs.remove(pos);
            if let (Some(rid), Some(client)) = (gone.remote_id, self.last_client.clone()) {
                self.closed_remote.insert(rid.clone());
                std::thread::spawn(move || {
                    let _ = client.send::<serde_json::Value>(
                        crate::api::client::Method::Delete,
                        &format!("/terminals/{rid}"),
                        None,
                    );
                });
            }
        }
        if self.active == id {
            self.active = self.tabs.last().map_or(0, |t| t.id);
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
            self.cfg.claude_cmd.clone(),
            self.cfg.claude_args.clone(),
        );
        if self.synced.as_ref() == Some(&now) {
            return;
        }
        let key = self.layout_key();
        let p = cx.prefs();
        p.set(&key, self.cfg.layout.id());
        p.set("terminal/scrollback", &now.1.to_string());
        p.set("terminal/claudeCmd", &now.2);
        p.set("terminal/claudeArgs", &now.3);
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
            if let Some(c) = p.get("terminal/claudeCmd") {
                self.cfg.claude_cmd = c.into();
            }
            if let Some(a) = p.get("terminal/claudeArgs") {
                self.cfg.claude_args = a.into();
            }
        }
    }

    /// Opens what another page asked for (a `SessionRequest` queued in `Nav::pending_session`).
    /// Claude command, arguments and scrollback (prefs `terminal/*`, applied to new terminals).
    pub fn settings_ui(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.label("Commande Claude");
            ui.add(egui::TextEdit::singleline(&mut self.cfg.claude_cmd).desired_width(160.0));
            ui.label("Arguments");
            ui.add(egui::TextEdit::singleline(&mut self.cfg.claude_args).desired_width(200.0));
            ui.label("Historique (lignes)");
            ui.add(egui::DragValue::new(&mut self.cfg.scrollback).range(100..=100_000));
        });
        ui::muted(ui, "L'historique s'applique aux nouveaux terminaux.");
    }

    pub fn open_request(&mut self, cx: &mut Cx, r: SessionRequest) {
        match r {
            SessionRequest::Shell { input } => {
                let cwd = self.default_cwd(cx);
                self.open_shell(cx.ctx, &cwd);
                if let (Some(i), Some(p)) = (input, self.tabs.last().and_then(|t| t.pty.as_ref())) {
                    p.write(i.into_bytes());
                }
            }
            SessionRequest::Resume { cwd, id, title } => {
                if !self.activate_resume(cx.ctx, &id) {
                    self.open_resume(cx.ctx, &cwd, &id, &title);
                }
            }
            SessionRequest::ClaudePending { action, title } => self.open_pending(action, &title),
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

    /// « Dicter »: focuses the active terminal, then (next frame) presses Win+H.
    pub fn dictate_button(&mut self, ui: &mut egui::Ui) {
        if !self.tabs.is_empty()
            && ui
                .button("🎤 Dicter")
                .on_hover_text("Dictée Windows (Win+H)")
                .clicked()
        {
            self.grab = true;
            self.dictate = 2;
            self.dictate_failed = false;
        }
        if self.dictate_failed {
            ui.colored_label(ui.visuals().error_fg_color, "Dictée Windows indisponible");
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
                    for t in &self.tabs {
                        let tone = match (t.alive(), t.exit()) {
                            _ if t.wait.is_some() => Tone::Warn,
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
                        if r.double_clicked() {
                            self.rename = Some((t.id, t.saved.title.clone()));
                        }
                        r.on_hover_text(format!(
                            "{}\n{}\nDouble-clic : renommer",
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
            self.open_shell(cx.ctx, &cwd);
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
                            b.add(
                                egui::Label::new(RichText::new(msg).color(Tone::Danger.color()))
                                    .wrap(),
                            );
                        });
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
            if t.wait.is_some() {
                ui.scope_builder(egui::UiBuilder::new().max_rect(body), |ui| {
                    ui.vertical_centered(|ui| {
                        ui.add_space(body.height() / 3.0);
                        ui.spinner();
                        ui.label("Préparation du worktree…");
                    });
                });
            }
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
        if self.dictate > 0 {
            self.dictate -= 1;
            if self.dictate == 0 {
                self.dictate_failed = !dictate::send_win_h();
            } else {
                cx.ctx.request_repaint();
            }
        }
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
}

/// Longest tab title before it is elided.
const TAB_TITLE_MAX: f32 = 180.0;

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
                    provider: String::new(),
                },
                SavedTab {
                    cwd: "D:/q".into(),
                    kind: Kind::Shell,
                    title: "Shell".into(),
                    claude_session_id: None,
                    provider: String::new(),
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
