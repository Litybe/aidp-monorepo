//! « Sessions »: the terminal / graphical workspace of the open sessions. The list of every session (past interactive
//! sessions of every provider from `GET /api/sessions/unified`, open tabs) lives in the global sidebar, fed by
//! `side_rows`; local metadata (status, pin, custom title) is kept in `aidp-desk-sessions.json` next to the desk config.
use super::issue::util::enc;
use super::terminal::{sessions::Worktree, Layout as TermLayout, TerminalPage};
use crate::actions::ActionState;
use crate::api::keys;
use crate::api::types::{List, Project, SessionRow};
use crate::cx::Cx;
use crate::format::now_ms;
use crate::nav::SessionRequest;
use crate::ui::{self, Tone};
use crate::undo::Op;
use egui::{Align, Layout, RichText, Ui};
use egui_phosphor::regular::PLUS;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

const KEY: &str = "claude-sessions";
const CLAUDE_PROVIDER: &str = "claude";
const FILE: &str = "aidp-desk-sessions.json";

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ProviderSession {
    pub id: String,
    /// Id of the provider that stores the session (`claude`, `antigravity`, `gemini`, an alias).
    pub provider: String,
    pub cwd: String,
    pub git_branch: Option<String>,
    pub first_prompt: String,
    pub modified: String,
    pub entrypoint: String,
    pub cost_usd: Option<f64>,
    pub model: Option<String>,
    /// Daemon session of a Studio/phone chat (headless: no interactive transcript to resume).
    pub daemon_id: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    EnCours,
    AReprendre,
    Termine,
    Archive,
}

pub const STATUSES: [Status; 4] = [
    Status::EnCours,
    Status::AReprendre,
    Status::Termine,
    Status::Archive,
];

impl Status {
    pub fn label(self) -> &'static str {
        match self {
            Status::EnCours => "en cours",
            Status::AReprendre => "à reprendre",
            Status::Termine => "terminé",
            Status::Archive => "archivé",
        }
    }
}

/// A local metadata edit asked by the sidebar, applied by `side_rows`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MetaAct {
    Status(Option<Status>),
    Pin,
    /// Empty = back to the original title.
    Rename(String),
}

/// The one `Meta` field an edit changed, with its value: replayed by undo / redo.
#[derive(Debug, Clone, PartialEq)]
pub enum MetaPatch {
    Status(Option<Status>),
    Pinned(bool),
    Title(Option<String>),
}

impl MetaPatch {
    pub fn apply(&self, m: &mut Meta) {
        match self.clone() {
            MetaPatch::Status(s) => m.status = s,
            MetaPatch::Pinned(p) => m.pinned = p,
            MetaPatch::Title(t) => m.title = t,
        }
    }
}

impl MetaAct {
    /// (undo, redo) patches of the field this edit touched.
    fn patches(&self, before: &Meta, after: &Meta) -> (MetaPatch, MetaPatch) {
        match self {
            MetaAct::Status(_) => (
                MetaPatch::Status(before.status),
                MetaPatch::Status(after.status),
            ),
            MetaAct::Pin => (
                MetaPatch::Pinned(before.pinned),
                MetaPatch::Pinned(after.pinned),
            ),
            MetaAct::Rename(_) => (
                MetaPatch::Title(before.title.clone()),
                MetaPatch::Title(after.title.clone()),
            ),
        }
    }
}

/// Undo-stack label of a metadata edit; `after` tells pin from unpin.
fn act_label(act: &MetaAct, after: &Meta) -> &'static str {
    match act {
        MetaAct::Status(Some(Status::Archive)) => "Archivage",
        MetaAct::Status(_) => "Changement de statut",
        MetaAct::Pin if after.pinned => "Épinglage",
        MetaAct::Pin => "Désépinglage",
        MetaAct::Rename(_) => "Renommage",
    }
}

/// An unknown `status` value (newer/older desk) reads as none instead of failing the whole file.
fn lenient_status<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Status>, D::Error> {
    let v = Option::<serde_json::Value>::deserialize(d)?;
    Ok(v.and_then(|v| serde_json::from_value(v).ok()))
}

/// Local, editable part of a session. Default = nothing to store.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Meta {
    #[serde(
        skip_serializing_if = "Option::is_none",
        deserialize_with = "lenient_status"
    )]
    pub status: Option<Status>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub pinned: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}

/// File shape: `{"sessions": {"<session id>": {"status": "a_reprendre", "pinned": true, "title": "..."}}}`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Metas {
    pub sessions: BTreeMap<String, Meta>,
}

impl Metas {
    /// Absent file = empty. Unreadable or unparsable file = empty too, but the raw file is first copied to
    /// `<file>.bak` so the next save cannot destroy it.
    pub fn load(path: &Path) -> Self {
        match std::fs::read_to_string(path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Self::default(),
            Err(_) => {
                let _ = std::fs::copy(path, path.with_extension("json.bak"));
                Self::default()
            }
            Ok(s) => serde_json::from_str(&s).unwrap_or_else(|_| {
                let _ = std::fs::write(path.with_extension("json.bak"), &s);
                Self::default()
            }),
        }
    }
    /// Re-reads the file, applies one edit and saves at once: other panes' edits to other ids survive.
    pub fn update(path: &Path, id: &str, f: impl FnOnce(&mut Meta)) -> Self {
        let mut m = Self::load(path);
        m.edit(id, f);
        m.save(path);
        m
    }
    /// Temp file then rename: a crash never leaves a half-written file.
    pub fn save(&self, path: &Path) {
        if let Ok(s) = serde_json::to_string_pretty(self) {
            if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
                let _ = std::fs::create_dir_all(dir);
            }
            let tmp = path.with_extension("json.tmp");
            if std::fs::write(&tmp, s).is_ok() {
                let _ = std::fs::rename(&tmp, path);
            }
        }
    }
    fn get(&self, id: &str) -> Option<&Meta> {
        self.sessions.get(id)
    }
    /// Edits one entry; an entry back to default is dropped.
    pub fn edit(&mut self, id: &str, f: impl FnOnce(&mut Meta)) {
        let mut m = self.sessions.remove(id).unwrap_or_default();
        f(&mut m);
        if m != Meta::default() {
            self.sessions.insert(id.into(), m);
        }
    }
}

fn status_of(metas: &Metas, id: &str) -> Option<Status> {
    metas.get(id).and_then(|m| m.status)
}

/// Effective status: live PTY > manual metadata > daemon session status > none.
pub fn effective_status(
    id: &str,
    metas: &Metas,
    running: &HashSet<String>,
    daemon: &HashMap<String, Status>,
) -> Option<Status> {
    if running.contains(id) {
        return Some(Status::EnCours);
    }
    status_of(metas, id).or_else(|| daemon.get(id).copied())
}

fn map_daemon_status(raw: &str) -> Option<Status> {
    match raw {
        "starting" | "running" | "waiting_user" | "cancelling" => Some(Status::EnCours),
        "done" => Some(Status::Termine),
        "failed" | "cancelled" | "orphaned" => Some(Status::AReprendre),
        _ => None,
    }
}

/// Custom title, else the first line of the first prompt.
pub fn title_of(s: &ProviderSession, metas: &Metas) -> String {
    if let Some(t) = metas.get(&s.id).and_then(|m| m.title.as_deref()) {
        return t.to_string();
    }
    match s.first_prompt.lines().find(|l| !l.trim().is_empty()) {
        Some(l) => l.trim().to_string(),
        None => "(sans titre)".into(),
    }
}

fn project_name(cwd: &str) -> String {
    cwd.rsplit(['/', '\\'])
        .find(|p| !p.is_empty())
        .unwrap_or(if cwd.is_empty() {
            "(sans dossier)"
        } else {
            cwd
        })
        .to_string()
}

fn clean_cwd(cwd: &str) -> &str {
    cwd.strip_prefix("\\\\?\\").unwrap_or(cwd)
}

/// Where a sidebar row sits: waiting for an answer, working, or over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SideGroup {
    Reply,
    Running,
    Done,
}

/// One session in the global sidebar.
#[derive(Debug, Clone)]
pub struct SideRow {
    pub group: SideGroup,
    pub title: String,
    /// Provider, or `shell` for a PC terminal.
    pub meta: String,
    /// Open tab shown in front.
    pub active: bool,
    /// What a click asks the Sessions page to do.
    pub open: SessionRequest,
    /// Session id the local metadata hangs on (none for a PC terminal).
    pub id: Option<String>,
    pub pinned: bool,
    pub status: Option<Status>,
    /// A custom title is set.
    pub titled: bool,
}

/// Closed sessions kept in the sidebar list (newest first).
const DONE_SHOWN: usize = 40;

/// Open tabs first, then the known sessions that have no tab, newest first. Archived sessions are left out.
fn side_rows_of(
    tabs: &[super::terminal::TabInfo],
    sessions: &[ProviderSession],
    metas: &Metas,
    running: &HashSet<String>,
    daemon: &HashMap<String, Status>,
    waiting: &HashSet<String>,
) -> Vec<SideRow> {
    let mut rows: Vec<SideRow> = tabs
        .iter()
        .map(|t| {
            let sid = t.session_id.as_deref();
            let group = if sid.is_some_and(|s| waiting.contains(s)) {
                SideGroup::Reply
            } else if t.alive || t.waiting {
                SideGroup::Running
            } else {
                SideGroup::Done
            };
            let meta = match (t.provider.as_str(), sid) {
                ("", None) => "shell",
                ("", Some(_)) => CLAUDE_PROVIDER,
                (p, _) => p,
            };
            SideRow {
                group,
                title: t.title.clone(),
                meta: meta.to_string(),
                active: t.active,
                open: SessionRequest::Tab(t.tab_id),
                id: sid.map(str::to_string),
                pinned: sid.and_then(|s| metas.get(s)).is_some_and(|m| m.pinned),
                status: sid.and_then(|s| effective_status(s, metas, running, daemon)),
                titled: sid
                    .and_then(|s| metas.get(s))
                    .is_some_and(|m| m.title.is_some()),
            }
        })
        .collect();
    let open: HashSet<&str> = tabs
        .iter()
        .filter_map(|t| t.session_id.as_deref())
        .collect();
    let mut done = 0;
    for s in sessions.iter().filter(|s| !open.contains(s.id.as_str())) {
        let st = effective_status(&s.id, metas, running, daemon);
        let group = match st {
            Some(Status::Archive) => continue,
            _ if waiting.contains(&s.id) => SideGroup::Reply,
            Some(Status::EnCours) => SideGroup::Running,
            _ => {
                done += 1;
                if done > DONE_SHOWN {
                    continue;
                }
                SideGroup::Done
            }
        };
        rows.push(SideRow {
            group,
            title: title_of(s, metas),
            meta: if s.provider.is_empty() {
                CLAUDE_PROVIDER.to_string()
            } else {
                s.provider.clone()
            },
            active: false,
            open: resume_request(s, title_of(s, metas)),
            id: Some(s.id.clone()),
            pinned: metas.get(&s.id).is_some_and(|m| m.pinned),
            status: st,
            titled: metas.get(&s.id).is_some_and(|m| m.title.is_some()),
        });
    }
    rows
}

/// A click on a closed session: a Studio/phone chat is replayed from the daemon, any other is resumed in a PTY.
fn resume_request(s: &ProviderSession, title: String) -> SessionRequest {
    let (cwd, provider, id) = (
        clean_cwd(&s.cwd).to_string(),
        s.provider.clone(),
        s.id.clone(),
    );
    match &s.daemon_id {
        Some(daemon) => SessionRequest::Follow {
            cwd,
            provider,
            id,
            daemon: daemon.clone(),
            title,
        },
        None => SessionRequest::Resume {
            cwd,
            provider,
            id,
            title,
        },
    }
}

type MetaEdit = Box<dyn FnOnce(&mut Meta)>;

/// « Nouvelle session » dialog state.
struct Dlg {
    folder: String,
    /// Folder whose branches are fetched (follows `folder` once the text field loses focus).
    fetch_for: String,
    worktree: bool,
    base: String,
    branch: String,
    err: String,
    /// `auto` (the daemon's routing decides) or a provider id.
    provider: String,
    /// Model of the new session (empty: the CLI's default) and its effort (empty: none).
    model: String,
    effort: String,
    /// Provider the model was picked for: another provider starts from its default again.
    model_of: String,
    /// Id of the route-preview action an « Auto » launch waits for.
    auto: Option<String>,
    /// Native folder picker running on its own thread.
    pick: Option<std::sync::mpsc::Receiver<Option<std::path::PathBuf>>>,
}

/// One model of `GET /api/sessions/launch-defaults`: the efforts it takes, the one picked first.
#[derive(Debug, Default, Clone, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct ModelChoice {
    id: String,
    label: String,
    efforts: Vec<String>,
    default_effort: Option<String>,
}

impl ModelChoice {
    fn first_effort(&self) -> String {
        self.default_effort.clone().unwrap_or_default()
    }
}

/// `GET /api/sessions/launch-defaults?provider=`: what a new session of that provider may run on.
#[derive(Debug, Default, Clone, Deserialize)]
#[serde(default)]
struct ModelList {
    models: Vec<ModelChoice>,
}

/// `GET /api/git/branches?path=`.
#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Branches {
    is_repo: bool,
    current: Option<String>,
    branches: Vec<String>,
}

const PROVIDER_PREF: &str = "sessions/provider";
const AUTO: &str = "auto";

/// Last choice if it is still offered and installed, else « Auto ».
fn initial_provider(saved: Option<&str>, choices: &[(String, bool)]) -> String {
    saved
        .filter(|s| choices.iter().any(|(id, found)| id == s && *found))
        .unwrap_or(AUTO)
        .to_string()
}

/// Provider the route preview picked (`chosen`, else the head of `chain`); « claude » plus a note when the
/// call failed or named an unknown provider.
fn auto_pick(
    reply: Option<&serde_json::Value>,
    ids: &[(String, bool)],
) -> (String, Option<String>) {
    let chosen = reply.and_then(|r| r["chosen"].as_str().or_else(|| r["chain"].get(0)?.as_str()));
    match chosen {
        Some(c) if ids.iter().any(|(id, found)| id == c && *found) => (c.into(), None),
        Some(c) => (
            "claude".into(),
            Some(format!("Routage auto : « {c} » indisponible, claude lancé")),
        ),
        None => (
            "claude".into(),
            Some("Routage auto indisponible, claude lancé".into()),
        ),
    }
}

fn branch_ok(b: &str) -> bool {
    let b = b.trim();
    !b.is_empty() && !b.starts_with('-') && !b.contains("..") && !b.contains(char::is_whitespace)
}

fn norm_path(p: &str) -> String {
    p.replace('\\', "/").trim_end_matches('/').to_lowercase()
}

/// True for a daemon worktree (listed, or under a worktree folder) or a linked git worktree (`.git` is a file).
fn is_worktree(p: &str, wts: &[String]) -> bool {
    let n = norm_path(p);
    wts.iter().any(|w| norm_path(w) == n)
        || [
            "/.aidp/worktrees/",
            "/.aidp/branch-worktrees/",
            "/.worktrees/",
        ]
        .iter()
        .any(|m| format!("{n}/").contains(m))
        || std::path::Path::new(p).join(".git").is_file()
}

/// Distinct known working folders: projects and folders of listed sessions, worktrees excluded.
fn folders(cx: &mut Cx, sessions: &[ProviderSession]) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    if let Some(p) = cx.get::<List<Project>>(keys::PROJECTS, "/projects").data {
        v.extend(p.0.iter().map(|p| p.path.clone()));
    }
    let wts: Vec<String> = cx
        .get::<List<Worktree>>(keys::WORKTREES, "/worktrees")
        .data
        .map(|w| w.0.iter().map(|w| w.path.clone()).collect())
        .unwrap_or_default();
    v.extend(sessions.iter().map(|s| s.cwd.clone()));
    let mut v: Vec<String> = v
        .iter()
        .map(|p| clean_cwd(p).to_string())
        .filter(|p| !p.is_empty() && !is_worktree(p, &wts))
        .collect();
    v.sort();
    v.dedup();
    v
}

pub struct SessionsPage {
    term: TerminalPage,
    settings: bool,
    running: HashSet<String>,
    prev_running: HashSet<String>,
    daemon_statuses: HashMap<String, Status>,
    /// Daemon sessions (ids and resume ids) that wait for an answer or a permission.
    waiting: HashSet<String>,
    dlg: Option<Dlg>,
    wt_seq: u32,
    metas: Option<Metas>,
    /// Rows of the global sidebar, rebuilt by `side_rows`.
    side: Vec<SideRow>,
}

impl Default for SessionsPage {
    fn default() -> Self {
        SessionsPage {
            term: TerminalPage::embedded(),
            settings: false,
            running: HashSet::new(),
            prev_running: HashSet::new(),
            daemon_statuses: HashMap::new(),
            waiting: HashSet::new(),
            dlg: None,
            wt_seq: 0,
            metas: None,
            side: Vec::new(),
        }
    }
}

impl SessionsPage {
    fn ensure_metas(&mut self) {
        if self.metas.is_none() {
            self.metas = Some(Metas::load(&crate::config::sibling(FILE)));
        }
    }

    fn mark_status(&mut self, id: &str, status: Option<Status>) {
        self.metas = Some(Metas::update(&crate::config::sibling(FILE), id, |m| {
            m.status = status
        }));
    }

    /// Background tick: keeps embedded terminals/worktrees alive and transitions finished sessions.
    pub fn tick(&mut self, cx: &mut Cx) {
        self.term.tick(cx);
        let now_running = self.term.running_ids();
        if now_running != self.prev_running {
            self.ensure_metas();
            let exits = self.term.tab_exits();
            let ended: Vec<String> = self
                .prev_running
                .difference(&now_running)
                .cloned()
                .collect();
            for id in ended {
                let cur = self
                    .metas
                    .as_ref()
                    .and_then(|m| m.get(&id))
                    .and_then(|m| m.status);
                if matches!(cur, None | Some(Status::EnCours)) {
                    let next = if exits.get(&id) == Some(&Some(0)) {
                        Status::Termine
                    } else {
                        Status::AReprendre
                    };
                    self.mark_status(&id, Some(next));
                }
            }
            self.running = now_running.clone();
            self.prev_running = now_running;
        }
    }

    /// Transfers live/waiting embedded sessions from a closing pane so they keep running.
    pub fn absorb_live_from(&mut self, other: &mut SessionsPage) {
        self.term.absorb_live_from(&mut other.term);
    }

    fn sync_daemon_statuses(&mut self, cx: &mut Cx) {
        let ds = cx.get::<List<SessionRow>>("sessions/list/all", "/sessions?limit=100");
        let Some(list) = ds.data.as_deref() else {
            return;
        };
        let mut map = HashMap::new();
        let mut waiting = HashSet::new();
        for s in &list.0 {
            let Some(st) = map_daemon_status(&s.status) else {
                continue;
            };
            let asks =
                s.status == crate::session_status::WAITING_USER || s.pending_question.is_some();
            for id in std::iter::once(s.id.as_str()).chain(s.resume_id()) {
                map.insert(id.to_string(), st);
                if asks && st == Status::EnCours {
                    waiting.insert(id.to_string());
                }
            }
        }
        if map != self.daemon_statuses {
            self.daemon_statuses = map;
        }
        self.waiting = waiting;
    }

    fn open_new_dialog(&mut self, cx: &mut Cx) {
        self.dlg = Some(Dlg {
            folder: String::new(),
            fetch_for: String::new(),
            worktree: false,
            base: String::new(),
            branch: format!("claude/{:x}", now_ms() as u64 & 0xff_ffff),
            err: String::new(),
            provider: initial_provider(
                cx.prefs().get(PROVIDER_PREF),
                &self.term.provider_choices(),
            ),
            model: String::new(),
            effort: String::new(),
            model_of: String::new(),
            auto: None,
            pick: None,
        });
    }

    /// Metadata, daemon statuses, open tabs and the merged session list, up to date for this frame.
    fn sync(&mut self, cx: &mut Cx) -> crate::store::Query<List<ProviderSession>> {
        self.ensure_metas();
        self.sync_daemon_statuses(cx);
        let now_running = self.term.running_ids();
        if now_running != self.running {
            self.running = now_running.clone();
            self.prev_running = now_running;
        }
        cx.get::<List<ProviderSession>>(KEY, "/sessions/unified?limit=200")
    }

    /// Ctrl+Z / Ctrl+Y: replays the inverse (or direct) operation of the last reversible action.
    pub fn apply_hist(&mut self, cx: &mut Cx, redo: bool) {
        let step = if redo {
            cx.nav.hist.redo()
        } else {
            cx.nav.hist.undo()
        };
        let Some((label, op)) = step else {
            cx.toast_ok(if redo {
                "Rien à rétablir"
            } else {
                "Rien à annuler"
            });
            return;
        };
        let msg = format!("{} : {label}", if redo { "Rétabli" } else { "Annulé" });
        match op {
            Op::Meta(id, p) => {
                self.metas = Some(Metas::update(&crate::config::sibling(FILE), &id, |x| {
                    p.apply(x)
                }));
            }
            // Toast after the daemon's answer; the `undo:` id keeps the replay out of the stack.
            Op::Post(path) => {
                cx.actions.send(
                    &format!("undo:{path}"),
                    crate::api::client::Method::Post,
                    &path,
                    None,
                    Some(&msg),
                );
                return;
            }
        }
        cx.toast_ok(&msg);
    }

    /// Rows of the global sidebar: open tabs and known sessions, by status.
    pub fn side_rows(&mut self, cx: &mut Cx) -> &[SideRow] {
        self.term.init(cx);
        self.term.sync_remote_tabs(cx);
        let q = self.sync(cx);
        if let Some((id, act)) = cx.nav.pending_meta.take() {
            let path = crate::config::sibling(FILE);
            let before = Metas::load(&path).get(&id).cloned().unwrap_or_default();
            let shown = act.clone();
            let f: MetaEdit = match act {
                MetaAct::Status(st) => Box::new(move |m| m.status = st),
                MetaAct::Pin => Box::new(|m| m.pinned = !m.pinned),
                MetaAct::Rename(t) => Box::new(move |m| {
                    m.title = Some(t.trim().to_string()).filter(|t| !t.is_empty())
                }),
            };
            let metas = Metas::update(&path, &id, f);
            let after = metas.get(&id).cloned().unwrap_or_default();
            if before != after {
                let (u, r) = shown.patches(&before, &after);
                cx.nav.hist.push(
                    act_label(&shown, &after),
                    Op::Meta(id.clone(), u),
                    Op::Meta(id, r),
                );
            }
            self.metas = Some(metas);
        }
        let sessions = q.data.as_deref().map_or(&[][..], |l| &l.0[..]);
        let metas = self.metas.take().unwrap_or_default();
        self.side = side_rows_of(
            &self.term.tab_infos(),
            sessions,
            &metas,
            &self.running,
            &self.daemon_statuses,
            &self.waiting,
        );
        self.metas = Some(metas);
        &self.side
    }

    pub fn ui(&mut self, ui: &mut Ui, cx: &mut Cx) {
        self.term.init(cx);
        self.term.sync_remote_tabs(cx);
        if let Some(r) = cx.nav.pending_session.take() {
            match r {
                SessionRequest::New => self.open_new_dialog(cx),
                r => self.term.open_request(cx, r),
            }
        }
        let q = self.sync(cx);
        let t = crate::theme::get();
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(t.canvas))
            .show_inside(ui, |ui| {
                self.workspace_toolbar(ui, cx);
                if self.term.has_tabs() {
                    self.term.show_embedded(ui, cx);
                } else {
                    self.empty_workspace(ui, cx);
                }
            });
        self.dialog(cx, q.data.as_deref().map_or(&[][..], |l| &l.0[..]));
    }

    fn workspace_toolbar(&mut self, ui: &mut Ui, cx: &mut Cx) {
        let t = crate::theme::get();
        egui::Frame::new()
            .fill(t.panel)
            .inner_margin(egui::Margin::symmetric(10, 4))
            .show(ui, |ui| {
                let r = ui.max_rect();
                ui.painter().hline(
                    r.x_range().expand(10.0),
                    r.bottom() + 4.0,
                    egui::Stroke::new(1.0, t.line),
                );
                ui.horizontal_wrapped(|ui| {
                    let cur = self.term.layout();
                    for (l, label) in [
                        (TermLayout::One, "1"),
                        (TermLayout::Two, "2 côte à côte"),
                        (TermLayout::Grid, "2×2"),
                    ] {
                        if ui.selectable_label(cur == l, label).clicked() {
                            self.term.set_layout(l);
                        }
                    }
                    if ui.selectable_label(self.settings, "Réglages").clicked() {
                        self.settings = !self.settings;
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if self.term.has_tabs() && ui::ghost_button(ui, "Fermer").clicked() {
                            self.term.close_active();
                        }
                        self.term.voice_button(ui, cx);
                    });
                });
                if self.settings {
                    self.term.settings_ui(ui);
                }
            });
    }

    fn empty_workspace(&mut self, ui: &mut Ui, cx: &mut Cx) {
        let t = crate::theme::get();
        ui.vertical_centered(|ui| {
            ui.add_space((ui.available_height() * 0.28).max(32.0));
            ui::card(ui, |ui| {
                ui.set_max_width(420.0);
                ui.label(
                    RichText::new("Aucune session ouverte")
                        .font(crate::theme::bold(15.0))
                        .color(t.ink),
                );
                ui.add_space(4.0);
                ui::muted(
                    ui,
                    "Sélectionnez une session à gauche pour la reprendre, ou démarrez une nouvelle session agent.",
                );
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if ui::primary_button(ui, &format!("{PLUS} Nouvelle session")).clicked() {
                        self.open_new_dialog(cx);
                    }
                    if ui.button("+ Shell").clicked() {
                        let cwd = cx
                            .get::<List<Project>>(keys::PROJECTS, "/projects")
                            .data
                            .as_deref()
                            .and_then(|l| {
                                l.0.iter()
                                    .find(|p| Some(&p.id) == cx.project.as_ref())
                                    .or_else(|| l.0.first())
                            })
                            .map_or_else(|| ".".into(), |p| p.path.clone());
                        self.term.open_shell(cx.ctx, &cwd);
                    }
                });
            });
        });
    }

    fn dialog(&mut self, cx: &mut Cx, sessions: &[ProviderSession]) {
        let Some(mut d) = self.dlg.take() else { return };
        let known = folders(cx, sessions);
        let br = (!d.fetch_for.is_empty()).then(|| {
            cx.get::<Branches>(
                &format!("git/branches/{}", d.fetch_for),
                &format!("/git/branches?path={}", enc(&d.fetch_for)),
            )
        });
        let info = br.as_ref().and_then(|q| q.data.clone());
        let is_repo = info.as_ref().is_some_and(|b| b.is_repo);
        if let Some(b) = info.as_ref().filter(|b| b.is_repo) {
            if !b.branches.contains(&d.base) {
                d.base = b
                    .current
                    .clone()
                    .or(b.branches.first().cloned())
                    .unwrap_or_default();
            }
        }
        if let Some(rx) = &d.pick {
            match rx.try_recv() {
                Ok(p) => {
                    d.pick = None;
                    if let Some(p) = p {
                        d.folder = p.to_string_lossy().into_owned();
                        d.fetch_for = d.folder.clone();
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
                Err(_) => d.pick = None,
            }
        }
        let choices = self.term.provider_choices();
        if d.model_of != d.provider {
            d.model_of = d.provider.clone();
            d.model.clear();
            d.effort.clear();
        }
        let catalog: Vec<ModelChoice> = if d.provider == AUTO {
            Vec::new()
        } else {
            cx.get::<ModelList>(
                &format!("sessions/launch-defaults/{}", d.provider),
                &format!("/sessions/launch-defaults?provider={}", enc(&d.provider)),
            )
            .data
            .map(|list| list.models.clone())
            .unwrap_or_default()
        };
        let picked = catalog.iter().find(|choice| choice.id == d.model).cloned();
        match &picked {
            Some(choice) if !choice.efforts.contains(&d.effort) => d.effort = choice.first_effort(),
            None if !d.model.is_empty() && !catalog.is_empty() => {
                d.model.clear();
                d.effort.clear();
            }
            _ => {}
        }
        let mut browse = false;
        let (mut go, mut cancel) = (false, false);
        let esc = ui::modal(cx.ctx, "sessions_new", "Nouvelle session", |ui| {
            ui.label("Dossier de travail");
            egui::ComboBox::from_id_salt("sess_folder")
                .height(260.0)
                .selected_text("Dossiers connus…")
                .width(380.0_f32.min(ui.available_width()))
                .show_ui(ui, |ui| {
                    for f in &known {
                        if ui.selectable_label(d.folder == *f, f).clicked() {
                            d.folder = f.clone();
                            d.fetch_for = f.clone();
                        }
                    }
                    ui.separator();
                    browse |= ui.selectable_label(false, "Nouveau dossier…").clicked();
                });
            let r = ui
                .horizontal(|ui| {
                    browse |= ui
                        .add_enabled(d.pick.is_none(), egui::Button::new("Parcourir…"))
                        .clicked();
                    ui.add(
                        egui::TextEdit::singleline(&mut d.folder)
                            .desired_width(f32::INFINITY)
                            .hint_text("ou un chemin"),
                    )
                })
                .inner;
            if !r.has_focus() {
                d.fetch_for = d.folder.trim().to_string();
            }
            ui.add_space(4.0);
            ui.label("Fournisseur");
            egui::ComboBox::from_id_salt("sess_provider")
                .height(260.0)
                .selected_text(if d.provider == AUTO {
                    "Auto"
                } else {
                    &d.provider
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut d.provider, AUTO.to_string(), "Auto");
                    for (id, found) in &choices {
                        ui.add_enabled_ui(*found, |ui| {
                            let l = if *found {
                                id.clone()
                            } else {
                                format!("{id} (introuvable)")
                            };
                            ui.selectable_value(&mut d.provider, id.clone(), l);
                        });
                    }
                });
            if !catalog.is_empty() {
                ui.add_space(4.0);
                ui.label("Modèle");
                egui::ComboBox::from_id_salt("sess_model")
                    .height(260.0)
                    .selected_text(if d.model.is_empty() {
                        "Par défaut"
                    } else {
                        &d.model
                    })
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_label(d.model.is_empty(), "Par défaut")
                            .clicked()
                        {
                            d.model.clear();
                            d.effort.clear();
                        }
                        for choice in &catalog {
                            let label = if choice.label.is_empty() {
                                &choice.id
                            } else {
                                &choice.label
                            };
                            if ui.selectable_label(d.model == choice.id, label).clicked() {
                                d.model = choice.id.clone();
                                d.effort = choice.first_effort();
                            }
                        }
                    });
                if let Some(choice) = picked.as_ref().filter(|choice| !choice.efforts.is_empty()) {
                    ui.label("Effort");
                    egui::ComboBox::from_id_salt("sess_effort")
                        .height(260.0)
                        .selected_text(&d.effort)
                        .show_ui(ui, |ui| {
                            for effort in &choice.efforts {
                                ui.selectable_value(&mut d.effort, effort.clone(), effort);
                            }
                        });
                }
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.add_enabled(
                    is_repo,
                    egui::Checkbox::new(&mut d.worktree, "Créer un worktree"),
                );
                if br.as_ref().is_some_and(|q| q.fetching) {
                    ui.spinner();
                } else if br.is_some() && !is_repo {
                    ui::muted(ui, "pas un dépôt git");
                }
            });
            if d.worktree && is_repo {
                let branches = info
                    .as_ref()
                    .map(|b| b.branches.clone())
                    .unwrap_or_default();
                ui.label("Branche de base");
                egui::ComboBox::from_id_salt("sess_base")
                    .height(260.0)
                    .selected_text(&d.base)
                    .width(380.0_f32.min(ui.available_width()))
                    .show_ui(ui, |ui| {
                        for b in &branches {
                            ui.selectable_value(&mut d.base, b.clone(), b);
                        }
                    });
                ui.label("Nouvelle branche");
                ui.add(egui::TextEdit::singleline(&mut d.branch).desired_width(f32::INFINITY));
                if branches.contains(&d.branch) {
                    ui::muted(ui, "branche existante : elle sera extraite");
                }
            }
            if !d.err.is_empty() {
                ui.colored_label(Tone::Danger.color(), &d.err);
            }
            ui::modal_footer(ui, |ui| {
                let wt = d.worktree && is_repo;
                let ok = d.auto.is_none()
                    && !d.folder.trim().is_empty()
                    && (!wt || branch_ok(&d.branch));
                let t = crate::theme::get();
                go = ui
                    .add_enabled(
                        ok,
                        egui::Button::new(
                            RichText::new("Créer")
                                .color(t.on_accent)
                                .font(crate::theme::bold(13.0)),
                        )
                        .fill(t.accent),
                    )
                    .clicked();
                cancel = ui::ghost_button(ui, "Annuler").clicked();
            });
        });
        if browse && d.pick.is_none() {
            let (tx, rx) = std::sync::mpsc::channel();
            let start = d.folder.trim().to_string();
            let ctx = cx.ctx.clone();
            std::thread::spawn(move || {
                let mut dlg = rfd::FileDialog::new();
                if Path::new(&start).is_dir() {
                    dlg = dlg.set_directory(&start);
                }
                let _ = tx.send(dlg.pick_folder());
                ctx.request_repaint();
            });
            d.pick = Some(rx);
        }
        if d.pick.is_some() {
            cx.ctx
                .request_repaint_after(std::time::Duration::from_millis(200));
        }
        let folder = d.folder.trim().to_string();
        if go && !Path::new(&folder).is_dir() {
            d.err = "Dossier introuvable.".into();
            go = false;
        }
        let mut done = false;
        let mut launch = None;
        if go {
            d.err.clear();
            if d.provider == AUTO {
                self.wt_seq += 1;
                let id = format!("sess-auto-{}", self.wt_seq);
                cx.post(
                    &id,
                    "/settings/providers/route-preview",
                    Some(serde_json::json!({})),
                    None,
                );
                d.auto = Some(id);
            } else {
                launch = Some(d.provider.clone());
            }
        }
        if let Some(id) = d.auto.clone() {
            match cx.actions.state(&id) {
                ActionState::Pending => cx
                    .ctx
                    .request_repaint_after(std::time::Duration::from_millis(100)),
                st => {
                    d.auto = None;
                    let reply = (st == ActionState::Done)
                        .then(|| cx.actions.take_result(&id))
                        .flatten();
                    let (p, note) = auto_pick(reply.as_ref(), &choices);
                    if let Some(n) = note {
                        cx.toasts.err(&n);
                    }
                    launch = Some(p);
                }
            }
        }
        if let Some(p) = launch {
            match self.term.select_provider(&p) {
                Err(e) => d.err = e,
                Ok(()) => {
                    let chosen =
                        (d.provider != AUTO && !d.model.is_empty()).then(|| d.model.clone());
                    let effort = chosen
                        .as_ref()
                        .and(Some(d.effort.clone()))
                        .filter(|effort| !effort.is_empty());
                    self.term.select_model(chosen, effort);
                    cx.prefs().set(PROVIDER_PREF, &d.provider);
                    if d.worktree && is_repo {
                        self.wt_seq += 1;
                        let id = format!("sess-wt-{}", self.wt_seq);
                        let branch = d.branch.trim().to_string();
                        let body =
                            serde_json::json!({"path": folder, "branch": branch, "base": d.base});
                        cx.post(&id, "/worktrees/create", Some(body), None);
                        self.term.open_pending(id, &branch);
                    } else {
                        self.term.open_new(cx.ctx, &folder, &project_name(&folder));
                    }
                    if let Some(sid) = self
                        .term
                        .tab_infos()
                        .last()
                        .and_then(|t| t.session_id.clone())
                    {
                        self.mark_status(&sid, Some(Status::EnCours));
                    }
                    done = true;
                }
            }
        }
        if !(done || cancel || esc) {
            self.dlg = Some(d);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worktrees_are_filtered_from_known_folders() {
        let wts = vec!["D:\\Game\\wt-a\\".to_string()];
        assert!(is_worktree("d:/game/WT-A", &wts));
        assert!(is_worktree("D:/game/.worktrees/x", &[]));
        assert!(is_worktree("D:/game/.aidp/branch-worktrees/b", &[]));
        assert!(!is_worktree("D:/nonexistent-aidp-test/game", &wts));
    }

    #[test]
    fn a_studio_chat_opens_as_a_daemon_replay_not_a_pty_resume() {
        let chat = ProviderSession {
            id: "phone".into(),
            provider: "hermes-claude".into(),
            cwd: "D:/game".into(),
            daemon_id: Some("daemon-1".into()),
            ..Default::default()
        };
        let chat_req = resume_request(&chat, "t".into());
        assert_eq!(
            chat_req,
            SessionRequest::Follow {
                cwd: "D:/game".into(),
                provider: "hermes-claude".into(),
                id: "phone".into(),
                daemon: "daemon-1".into(),
                title: "t".into(),
            }
        );
        let on_disk = resume_request(&s("a", "D:/p", "x", "2026"), "t".into());
        assert!(matches!(on_disk, SessionRequest::Resume { .. }));
    }

    fn s(id: &str, cwd: &str, prompt: &str, modified: &str) -> ProviderSession {
        ProviderSession {
            id: id.into(),
            cwd: cwd.into(),
            first_prompt: prompt.into(),
            modified: modified.into(),
            git_branch: Some("main".into()),
            ..Default::default()
        }
    }
    fn data() -> Vec<ProviderSession> {
        vec![
            s("a", "D:\\p\\alpha", "fix the bug", "2026-01-03"),
            s("b", "D:\\p\\beta", "add feature\nsecond line", "2026-01-05"),
            s("c", "D:\\p\\alpha", "refactor", "2026-01-04"),
        ]
    }
    #[test]
    fn branch_names() {
        assert!(branch_ok("claude/ab12"));
        assert!(!branch_ok(" ") && !branch_ok("a b") && !branch_ok("-x") && !branch_ok("a..b"));
    }

    #[test]
    fn patch_touches_one_field() {
        let before = Meta {
            pinned: true,
            ..Meta::default()
        };
        let after = Meta {
            title: Some("T".into()),
            ..before.clone()
        };
        let (undo, redo) = MetaAct::Rename("T".into()).patches(&before, &after);
        // Pinned elsewhere meanwhile: undoing the rename must not restore the old pin.
        let mut now = Meta {
            pinned: false,
            ..after.clone()
        };
        undo.apply(&mut now);
        assert_eq!((now.title.clone(), now.pinned), (None, false));
        redo.apply(&mut now);
        assert_eq!(now.title.as_deref(), Some("T"));
    }

    #[test]
    fn side_rows_group_by_status() {
        let mut m = Metas::default();
        m.edit("arch", |x| x.status = Some(Status::Archive));
        m.edit("fin", |x| x.status = Some(Status::Termine));
        let list = vec![
            s("ask", "D:/p", "q", "2026-01-05"),
            s("run", "D:/p", "r", "2026-01-04"),
            s("fin", "D:/p", "f", "2026-01-03"),
            s("arch", "D:/p", "a", "2026-01-02"),
            s("open", "D:/p", "o", "2026-01-01"),
        ];
        let daemon: HashMap<String, Status> = [
            ("ask".into(), Status::EnCours),
            ("run".into(), Status::EnCours),
        ]
        .into();
        let waiting: HashSet<String> = ["ask".into(), "open".into()].into();
        let tabs = vec![
            super::super::terminal::TabInfo {
                tab_id: 7,
                session_id: Some("open".into()),
                title: "ouvert".into(),
                provider: String::new(),
                alive: true,
                waiting: false,
                active: true,
            },
            super::super::terminal::TabInfo {
                tab_id: 8,
                session_id: None,
                title: "PowerShell".into(),
                provider: String::new(),
                alive: true,
                waiting: false,
                active: false,
            },
        ];
        let rows = side_rows_of(&tabs, &list, &m, &HashSet::new(), &daemon, &waiting);
        let g: Vec<_> = rows.iter().map(|r| (r.title.as_str(), r.group)).collect();
        assert_eq!(
            g,
            [
                ("ouvert", SideGroup::Reply),
                ("PowerShell", SideGroup::Running),
                ("q", SideGroup::Reply),
                ("r", SideGroup::Running),
                ("f", SideGroup::Done),
            ]
        );
        assert_eq!(rows[1].meta, "shell");
        assert_eq!(rows[0].open, SessionRequest::Tab(7));
    }

    #[test]
    fn titles() {
        let d = data();
        let mut m = Metas::default();
        assert_eq!(title_of(&d[1], &m), "add feature");
        m.edit("b", |x| x.title = Some("Mon titre".into()));
        assert_eq!(title_of(&d[1], &m), "Mon titre");
    }

    #[test]
    fn metas_round_trip_and_unknown_ids() {
        let mut m = Metas::default();
        m.edit("a", |x| {
            x.status = Some(Status::AReprendre);
            x.pinned = true;
        });
        m.edit("ghost", |x| x.pinned = true);
        m.edit("b", |x| x.pinned = true);
        m.edit("b", |x| x.pinned = false);
        assert!(m.get("b").is_none(), "default entries are dropped");
        let p =
            std::env::temp_dir().join(format!("aidp-desk-sessions-{}.json", std::process::id()));
        m.save(&p);
        assert!(std::fs::read_to_string(&p).unwrap().contains("a_reprendre"));
        assert_eq!(Metas::load(&p), m);
        let _ = std::fs::remove_file(&p);
        assert_eq!(Metas::load(&p), Metas::default(), "missing file");
        assert!(!p.with_extension("json.bak").exists());
    }

    #[test]
    fn effective_status_priority() {
        let mut m = Metas::default();
        m.edit("a", |x| x.status = Some(Status::Termine));
        let running: HashSet<String> = ["a".into()].into();
        let daemon: HashMap<String, Status> = [
            ("a".into(), Status::AReprendre),
            ("b".into(), Status::AReprendre),
        ]
        .into();
        assert_eq!(
            effective_status("a", &m, &running, &daemon),
            Some(Status::EnCours)
        );
        assert_eq!(
            effective_status("a", &m, &HashSet::new(), &daemon),
            Some(Status::Termine)
        );
        assert_eq!(
            effective_status("b", &m, &HashSet::new(), &daemon),
            Some(Status::AReprendre)
        );
        assert_eq!(effective_status("c", &m, &HashSet::new(), &daemon), None);
    }

    #[test]
    fn corrupt_file_kept_as_bak_and_unknown_status_tolerated() {
        let p =
            std::env::temp_dir().join(format!("aidp-desk-sess-bad-{}.json", std::process::id()));
        let bak = p.with_extension("json.bak");
        std::fs::write(&p, "{ not json").unwrap();
        assert_eq!(Metas::load(&p), Metas::default());
        assert_eq!(std::fs::read_to_string(&bak).unwrap(), "{ not json");
        Metas::update(&p, "a", |m| m.pinned = true);
        assert_eq!(std::fs::read_to_string(&bak).unwrap(), "{ not json");
        std::fs::write(
            &p,
            r#"{"sessions":{"a":{"status":"futur","pinned":true,"title":"T"}}}"#,
        )
        .unwrap();
        let m = Metas::load(&p);
        let a = m.get("a").unwrap();
        assert_eq!(
            (a.status, a.pinned, a.title.as_deref()),
            (None, true, Some("T"))
        );
        let _ = std::fs::remove_file(&p);
        let _ = std::fs::remove_file(&bak);
    }

    #[test]
    fn update_merges_with_other_panes_edits() {
        let p =
            std::env::temp_dir().join(format!("aidp-desk-sess-mrg-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&p);
        let stale = Metas::update(&p, "a", |m| m.pinned = true);
        Metas::update(&p, "b", |m| m.title = Some("B".into()));
        // pane 1 still holds `stale` (only "a"); its next edit must keep "b".
        let _ = stale;
        let m = Metas::update(&p, "c", |m| m.pinned = true);
        assert_eq!(m.sessions.len(), 3);
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn provider_choice() {
        let ch = vec![
            ("claude".to_string(), true),
            ("agy".into(), false),
            ("free".into(), true),
        ];
        assert_eq!(initial_provider(Some("free"), &ch), "free");
        assert_eq!(initial_provider(Some("agy"), &ch), "auto");
        assert_eq!(initial_provider(Some("zzz"), &ch), "auto");
        assert_eq!(initial_provider(None, &ch), "auto");
        let mut p = crate::config::Prefs::new(Default::default());
        p.set(PROVIDER_PREF, "free");
        assert_eq!(initial_provider(p.get(PROVIDER_PREF), &ch), "free");
        let r = |v: &str| serde_json::from_str::<serde_json::Value>(v).unwrap();
        assert_eq!(
            auto_pick(Some(&r(r#"{"chosen":"free"}"#)), &ch),
            ("free".into(), None)
        );
        assert_eq!(
            auto_pick(Some(&r(r#"{"chain":["free","claude"]}"#)), &ch).0,
            "free"
        );
        assert!(auto_pick(Some(&r(r#"{"chosen":"agy"}"#)), &ch).1.is_some());
        assert_eq!(auto_pick(None, &ch).0, "claude");
        assert!(auto_pick(Some(&r("{}")), &ch).1.is_some());
    }

    #[test]
    fn external_sessions_payload_carries_the_provider() {
        // Bare array, as `GET /external-sessions` answers.
        let j = r#"[
          {"id":"g1","cwd":"D:/p","gitBranch":null,"firstPrompt":"hi","started":null,"modified":"2026-01-01T10:00:00Z","entrypoint":"","costUsd":null,"model":null,"provider":"antigravity"},
          {"id":"c1","cwd":"D:/p","firstPrompt":"yo","modified":"2026-01-02T10:00:00Z","entrypoint":"cli","provider":"claude"}]"#;
        let l: List<ProviderSession> = serde_json::from_str(j).unwrap();
        assert_eq!(
            (l.0[0].provider.as_str(), l.0[1].provider.as_str()),
            ("antigravity", "claude")
        );
    }

    #[test]
    fn gateway_payload_deserialises() {
        let j = r#"{"items":[
          {"id":"1","cwd":"D:/p","gitBranch":null,"firstPrompt":"hi","started":null,"modified":"2026-01-01T10:00:00Z","entrypoint":"cli","costUsd":null,"model":null},
          {"id":"2","cwd":"D:/q","gitBranch":"main","firstPrompt":"yo","started":"2026-01-01T09:00:00Z","modified":"2026-01-02T10:00:00Z","entrypoint":"claude-desktop","costUsd":1.5,"model":"opus"}]}"#;
        let l: List<ProviderSession> = serde_json::from_str(j).unwrap();
        assert_eq!(l.0.len(), 2);
        assert_eq!(
            (
                l.0[0].git_branch.clone(),
                l.0[0].cost_usd,
                l.0[0].model.clone()
            ),
            (None, None, None)
        );
        assert_eq!(
            (
                l.0[1].git_branch.as_deref(),
                l.0[1].cost_usd,
                l.0[1].model.as_deref()
            ),
            (Some("main"), Some(1.5), Some("opus"))
        );
    }
}
