//! « Sessions »: past interactive sessions of every provider (`GET /api/external-sessions`), grouped by project, with
//! local metadata (status, pin, custom title) kept in `aidp-desk-sessions.json` next to the desk config.
//! Filtering / grouping / sorting are pure functions rebuilt only when an input changes, never per row per frame.
use super::issue::util::enc;
use super::terminal::{
    sessions::{DSession, Worktree},
    Layout as TermLayout, TerminalPage,
};
use crate::actions::ActionState;
use crate::api::keys;
use crate::api::types::{List, Project, SessionRow};
use crate::cx::Cx;
use crate::format::{now_ms, parse_rfc3339, relative, usd};
use crate::palette::matches;
use crate::ui::{self, Tone};
use egui::{Align, Align2, Layout, RichText, Sense, Ui};
use egui_phosphor::regular::{
    ARROWS_CLOCKWISE, CARET_DOWN, CARET_RIGHT, FOLDER, GIT_BRANCH, PLUS, PUSH_PIN, SIDEBAR_SIMPLE,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;

const KEY: &str = "claude-sessions";
const STUDIO_CHAT: &str = "studio-chat";
const CLAUDE_PROVIDER: &str = "claude";
const FILE: &str = "aidp-desk-sessions.json";
const PREF_SIDE: &str = "sessions/side";
const ROW_H: f32 = 34.0;
const HEAD_GAP: f32 = 6.0;
const SIZE_SMALL: f32 = crate::theme::SIZE_SMALL;
const SIZE_BODY: f32 = crate::theme::SIZE_BODY;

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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    EnCours,
    AReprendre,
    Termine,
    Archive,
}

const STATUSES: [Status; 4] = [
    Status::EnCours,
    Status::AReprendre,
    Status::Termine,
    Status::Archive,
];

impl Status {
    fn label(self) -> &'static str {
        match self {
            Status::EnCours => "en cours",
            Status::AReprendre => "à reprendre",
            Status::Termine => "terminé",
            Status::Archive => "archivé",
        }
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    /// Everything but archived.
    All,
    Unset,
    Is(Status),
}

const FILTERS: [(Filter, &str); 6] = [
    (Filter::All, "Tous"),
    (Filter::Is(Status::EnCours), "En cours"),
    (Filter::Is(Status::AReprendre), "À reprendre"),
    (Filter::Is(Status::Termine), "Terminé"),
    (Filter::Unset, "Sans statut"),
    (Filter::Is(Status::Archive), "Archivé"),
];

fn passes(f: Filter, status: Option<Status>) -> bool {
    match f {
        Filter::All => status != Some(Status::Archive),
        Filter::Unset => status.is_none(),
        Filter::Is(s) => status == Some(s),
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

/// Sessions per filter chip, in `FILTERS` order.
pub fn counts(
    sessions: &[ProviderSession],
    metas: &Metas,
    running: &HashSet<String>,
    daemon: &HashMap<String, Status>,
) -> [usize; 6] {
    FILTERS.map(|(f, _)| {
        sessions
            .iter()
            .filter(|s| passes(f, effective_status(&s.id, metas, running, daemon)))
            .count()
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupBy {
    Project,
    Status,
}

pub struct Group {
    pub key: String,
    pub title: String,
    /// Muted detail (full path for a project).
    pub sub: String,
    /// Indices into the session slice.
    pub items: Vec<usize>,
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

pub fn project_name(cwd: &str) -> String {
    cwd.rsplit(['/', '\\'])
        .find(|p| !p.is_empty())
        .unwrap_or(if cwd.is_empty() {
            "(sans dossier)"
        } else {
            cwd
        })
        .to_string()
}

const SEPS: [char; 2] = ['/', '\\'];

/// Repo root of a session folder: the path above the first `.claude` component (worktrees live there),
/// else the folder itself.
pub fn project_root(cwd: &str) -> &str {
    let mut start = 0;
    for part in cwd.split(SEPS) {
        if start > 0 && part.eq_ignore_ascii_case(".claude") {
            return cwd[..start].trim_end_matches(SEPS);
        }
        start += part.len() + 1;
    }
    cwd
}

fn in_worktree(cwd: &str) -> bool {
    project_root(cwd).len() < cwd.trim_end_matches(SEPS).len()
}

/// Group key of a project root: case-insensitive, separator- and trailing-separator-insensitive.
fn root_key(root: &str) -> String {
    root.trim_end_matches(SEPS)
        .replace('/', "\\")
        .to_lowercase()
}

fn dot_color(st: Option<Status>) -> egui::Color32 {
    let t = crate::theme::get();
    match st {
        Some(Status::EnCours) => t.running,
        Some(Status::AReprendre) => t.accent,
        Some(Status::Termine) => t.success,
        _ => t.ink_muted,
    }
}

/// One-line galley, ellipsised at `max_w`; `size` 0 = semibold 13.
fn galley(
    ui: &Ui,
    text: &str,
    size: f32,
    color: egui::Color32,
    max_w: f32,
) -> std::sync::Arc<egui::Galley> {
    let font = if size == 0.0 {
        crate::theme::bold(SIZE_BODY)
    } else {
        egui::FontId::proportional(size)
    };
    let mut job = egui::text::LayoutJob::simple(text.into(), font, color, max_w);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    ui.fonts(|f| f.layout_job(job))
}

/// `il y a 3 min`; `—` when the date does not parse.
pub fn ago(iso: &str, now: f64) -> String {
    parse_rfc3339(iso).map_or("—".into(), |t| relative(t, now))
}

fn clean_cwd(cwd: &str) -> &str {
    cwd.strip_prefix("\\\\?\\").unwrap_or(cwd)
}

/// Filter (search + status), sort (pinned first, then newest) and group. Groups: newest first (project) or
/// in status order.
pub fn build(
    sessions: &[ProviderSession],
    metas: &Metas,
    running: &HashSet<String>,
    daemon: &HashMap<String, Status>,
    q: &str,
    filter: Filter,
    by: GroupBy,
) -> Vec<Group> {
    let mut idx: Vec<usize> = (0..sessions.len())
        .filter(|&i| {
            let s = &sessions[i];
            passes(filter, effective_status(&s.id, metas, running, daemon))
                && (q.trim().is_empty()
                    || matches(
                        q,
                        &format!(
                            "{} {} {} {}",
                            title_of(s, metas),
                            s.first_prompt,
                            s.cwd,
                            s.git_branch.as_deref().unwrap_or("")
                        ),
                    ))
        })
        .collect();
    let pinned = |i: usize| metas.get(&sessions[i].id).is_some_and(|m| m.pinned);
    idx.sort_by(|&a, &b| {
        pinned(b)
            .cmp(&pinned(a))
            .then_with(|| sessions[b].modified.cmp(&sessions[a].modified))
    });
    let mut groups: Vec<Group> = Vec::new();
    let mut pos: HashMap<String, usize> = HashMap::new();
    for i in idx {
        let s = &sessions[i];
        let (key, title, sub) = match by {
            GroupBy::Project => {
                let c = project_root(clean_cwd(&s.cwd));
                (root_key(c), project_name(c), c.to_string())
            }
            GroupBy::Status => {
                let l = effective_status(&s.id, metas, running, daemon)
                    .map_or("Sans statut", |st| st.label());
                (l.to_string(), l.to_string(), String::new())
            }
        };
        let g = *pos.entry(key.clone()).or_insert_with(|| {
            groups.push(Group {
                key,
                title,
                sub,
                items: Vec::new(),
            });
            groups.len() - 1
        });
        groups[g].items.push(i);
    }
    match by {
        GroupBy::Project => {
            let newest = |g: &Group| g.items.iter().map(|&i| sessions[i].modified.as_str()).max();
            groups.sort_by(|a, b| newest(b).cmp(&newest(a)));
        }
        GroupBy::Status => {
            let rank = |g: &Group| match g.key.as_str() {
                "en cours" => 0,
                "à reprendre" => 1,
                "terminé" => 2,
                "archivé" => 4,
                _ => 3,
            };
            groups.sort_by_key(rank);
        }
    }
    groups
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Line {
    Header(usize),
    Row(usize),
}

/// Flat list for the virtualised scroll area; a collapsed group keeps only its header.
pub fn lines(groups: &[Group], collapsed: &HashSet<String>) -> Vec<Line> {
    let mut out = Vec::new();
    for (g, grp) in groups.iter().enumerate() {
        out.push(Line::Header(g));
        if !collapsed.contains(&grp.key) {
            out.extend(grp.items.iter().map(|&i| Line::Row(i)));
        }
    }
    out
}

struct Cache {
    ptr: usize,
    groups: Vec<Group>,
    lines: Vec<Line>,
    counts: [usize; 6],
}

type MetaEdit = Box<dyn FnOnce(&mut Meta)>;

enum Act {
    Resume {
        cwd: String,
        provider: String,
        id: String,
        title: String,
    },
    New {
        cwd: String,
        title: String,
    },
    Status(String, Option<Status>),
    Pin(String),
    Rename(String, String),
    Toggle(String),
}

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

/// One model of `GET /api/providers/:id/models`: the efforts it takes, the one picked first.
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
        self.default_effort
            .clone()
            .filter(|effort| self.efforts.contains(effort))
            .or_else(|| self.efforts.first().cloned())
            .unwrap_or_default()
    }
}

/// `GET /api/providers/:id/models`: what a new session of that provider may run on.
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

/// Distinct known working folders: projects, worktrees, folders of listed sessions.
fn folders(cx: &mut Cx, sessions: &[ProviderSession]) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    if let Some(p) = cx.get::<List<Project>>(keys::PROJECTS, "/projects").data {
        v.extend(p.0.iter().map(|p| p.path.clone()));
    }
    if let Some(w) = cx.get::<List<Worktree>>(keys::WORKTREES, "/worktrees").data {
        v.extend(w.0.iter().map(|w| w.path.clone()));
    }
    v.extend(sessions.iter().map(|s| s.cwd.clone()));
    let mut v: Vec<String> = v
        .iter()
        .map(|p| clean_cwd(p).to_string())
        .filter(|p| !p.is_empty())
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
    side: Option<bool>,
    dlg: Option<Dlg>,
    wt_seq: u32,
    q: String,
    filter: Filter,
    by: GroupBy,
    collapsed: HashSet<String>,
    metas: Option<Metas>,
    cache: Option<Cache>,
    stale: bool,
    merged: Option<Merged>,
    rename: Option<(String, String)>,
    exists: HashMap<String, bool>,
}

impl Default for SessionsPage {
    fn default() -> Self {
        SessionsPage {
            term: TerminalPage::embedded(),
            settings: false,
            running: HashSet::new(),
            prev_running: HashSet::new(),
            daemon_statuses: HashMap::new(),
            side: None,
            dlg: None,
            wt_seq: 0,
            q: String::new(),
            filter: Filter::All,
            by: GroupBy::Project,
            collapsed: HashSet::new(),
            metas: None,
            cache: None,
            stale: true,
            merged: None,
            rename: None,
            exists: HashMap::new(),
        }
    }
}

/// Transcripts on disk plus the chats started from Studio or the phone, rebuilt only when one input changes.
struct Merged {
    key: (usize, usize),
    list: Arc<List<ProviderSession>>,
}

/// Studio and phone conversations run headless, so their transcripts are not on the interactive list: they join it here.
fn with_studio_chats(files: &[ProviderSession], rows: &[SessionRow]) -> Vec<ProviderSession> {
    let known: HashSet<&str> = files.iter().map(|s| s.id.as_str()).collect();
    let chats = rows.iter().filter_map(|row| {
        let id = row.resume_id()?;
        let cwd = row.cwd.as_deref().filter(|c| !c.is_empty())?;
        let from_chat = row.origin.as_ref().is_some_and(|o| o.kind == STUDIO_CHAT);
        if !from_chat || known.contains(id) {
            return None;
        }
        let first_prompt = row
            .title
            .clone()
            .or_else(|| row.last_text.clone())
            .unwrap_or_default();
        Some(ProviderSession {
            id: id.to_string(),
            provider: row
                .provider
                .clone()
                .unwrap_or_else(|| CLAUDE_PROVIDER.to_string()),
            cwd: cwd.strip_prefix("\\\\?\\").unwrap_or(cwd).to_string(),
            first_prompt,
            modified: row
                .ended_at
                .clone()
                .or_else(|| row.started_at.clone())
                .unwrap_or_default(),
            entrypoint: STUDIO_CHAT.to_string(),
            model: row.model.clone(),
            ..ProviderSession::default()
        })
    });
    let mut all: Vec<ProviderSession> = files.iter().cloned().chain(chats).collect();
    all.sort_by(|a, b| b.modified.cmp(&a.modified));
    all
}

impl SessionsPage {
    fn with_chats(
        &mut self,
        files: crate::store::Query<List<ProviderSession>>,
        chats: &crate::store::Query<List<SessionRow>>,
    ) -> crate::store::Query<List<ProviderSession>> {
        let Some(file_list) = files.data.clone() else {
            return files;
        };
        let rows = chats.data.clone();
        let key = (
            Arc::as_ptr(&file_list) as usize,
            rows.as_ref().map_or(0, |r| Arc::as_ptr(r) as usize),
        );
        if self.merged.as_ref().is_none_or(|m| m.key != key) {
            let rows = rows.as_deref().map_or(&[][..], |l| &l.0[..]);
            self.merged = Some(Merged {
                key,
                list: Arc::new(List(with_studio_chats(&file_list.0, rows))),
            });
        }
        crate::store::Query {
            data: self.merged.as_ref().map(|m| m.list.clone()),
            ..files
        }
    }

    fn side_shown(&mut self, cx: &mut Cx) -> bool {
        *self
            .side
            .get_or_insert_with(|| cx.prefs().parse::<bool>(PREF_SIDE).unwrap_or(true))
    }

    fn set_side(&mut self, cx: &mut Cx, shown: bool) {
        self.side = Some(shown);
        cx.prefs().set(PREF_SIDE, &shown.to_string());
    }

    fn ensure_metas(&mut self) {
        if self.metas.is_none() {
            self.metas = Some(Metas::load(&crate::config::sibling(FILE)));
        }
    }

    fn mark_status(&mut self, id: &str, status: Option<Status>) {
        self.metas = Some(Metas::update(&crate::config::sibling(FILE), id, |m| {
            m.status = status
        }));
        self.stale = true;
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
            self.stale = true;
        }
    }

    /// Transfers live/waiting embedded sessions from a closing pane so they keep running.
    pub fn absorb_live_from(&mut self, other: &mut SessionsPage) {
        self.term.absorb_live_from(&mut other.term);
        self.stale = true;
    }

    fn sync_daemon_statuses(&mut self, cx: &mut Cx) {
        let ds = cx.get::<List<DSession>>("sessions/list/all", "/sessions?limit=100");
        let Some(list) = ds.data.as_deref() else {
            return;
        };
        let mut map = HashMap::new();
        for s in &list.0 {
            let Some(st) = map_daemon_status(&s.status) else {
                continue;
            };
            map.insert(s.id.clone(), st);
            if let Some(rid) = s.resume_id() {
                map.insert(rid.to_string(), st);
            }
        }
        if map != self.daemon_statuses {
            self.daemon_statuses = map;
            self.stale = true;
        }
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

    pub fn ui(&mut self, ui: &mut Ui, cx: &mut Cx) {
        self.term.init(cx);
        self.term.sync_remote_tabs(cx);
        if let Some(r) = cx.nav.pending_session.take() {
            self.term.open_request(cx, r);
        }
        self.ensure_metas();
        self.sync_daemon_statuses(cx);
        let now_running = self.term.running_ids();
        if now_running != self.running {
            self.running = now_running.clone();
            self.prev_running = now_running;
            self.stale = true;
        }
        let files = cx.get::<List<ProviderSession>>(KEY, "/external-sessions");
        let chats = cx.get::<List<SessionRow>>(keys::SESSIONS_LIST, "/sessions?limit=200");
        let q = self.with_chats(files, &chats);
        let avail = ui.available_width();
        let side_open = self.side_shown(cx);
        let t = crate::theme::get();
        if side_open {
            egui::SidePanel::left(ui.id().with("sessions_side"))
                .resizable(true)
                .default_width((avail * 0.34).clamp(240.0, 420.0))
                .min_width(200.0_f32.min(avail * 0.5))
                .max_width(avail * 0.65)
                .frame(egui::Frame::new().fill(t.panel))
                .show_inside(ui, |ui| {
                    let r = ui.max_rect();
                    ui.painter()
                        .vline(r.right(), r.y_range(), egui::Stroke::new(1.0, t.line));
                    self.left(ui, cx, &q);
                });
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(t.canvas))
            .show_inside(ui, |ui| {
                self.workspace_toolbar(ui, cx, side_open);
                if self.term.has_tabs() {
                    self.term.show_embedded(ui, cx);
                } else {
                    self.empty_workspace(ui, cx);
                }
            });
        self.dialog(cx, q.data.as_deref().map_or(&[][..], |l| &l.0[..]));
    }

    fn workspace_toolbar(&mut self, ui: &mut Ui, cx: &mut Cx, side_open: bool) {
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
                    if ui::ghost_button(ui, SIDEBAR_SIMPLE)
                        .on_hover_text(if side_open {
                            "Masquer le panneau des sessions"
                        } else {
                            "Afficher le panneau des sessions"
                        })
                        .clicked()
                    {
                        self.set_side(cx, !side_open);
                    }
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
                        if !side_open
                            && ui::primary_button(ui, &format!("{PLUS} Nouvelle")).clicked()
                        {
                            self.open_new_dialog(cx);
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

    fn left(&mut self, ui: &mut Ui, cx: &mut Cx, q: &crate::store::Query<List<ProviderSession>>) {
        let t = crate::theme::get();
        ui.add_space(8.0);
        let tabs = self.term.tab_infos();
        let mut new_dlg = false;
        let mut collapse_clicked = false;
        ui.horizontal(|ui| {
            ui.add_space(12.0);
            ui.label(RichText::new("Sessions").font(crate::theme::bold(15.0)));
            if !tabs.is_empty() {
                ui::count_pill(ui, tabs.len());
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(10.0);
                collapse_clicked = ui::ghost_button(ui, SIDEBAR_SIMPLE)
                    .on_hover_text("Masquer le panneau")
                    .clicked();
                new_dlg = ui
                    .add(
                        egui::Button::new(
                            RichText::new(format!("{PLUS} Nouvelle"))
                                .color(t.on_accent)
                                .font(crate::theme::bold(12.5)),
                        )
                        .fill(t.accent)
                        .stroke(egui::Stroke::NONE),
                    )
                    .clicked();
            });
        });
        if collapse_clicked {
            self.set_side(cx, false);
        }
        if new_dlg {
            self.open_new_dialog(cx);
        }
        ui.add_space(8.0);
        egui::Frame::new()
            .inner_margin(egui::Margin::symmetric(12, 0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let w = ui.available_width();
                    if ui::search_field(ui, &mut self.q, "Titre, prompt, dossier, branche", w)
                        .changed()
                    {
                        self.stale = true;
                    }
                });
                ui.add_space(6.0);
                let counts = self.cache.as_ref().map(|c| c.counts).unwrap_or_default();
                ui.horizontal_wrapped(|ui| {
                    for (i, (f, label)) in FILTERS.iter().enumerate() {
                        if chip(ui, self.filter == *f, &format!("{label} {}", counts[i])) {
                            self.filter = *f;
                            self.stale = true;
                        }
                    }
                });
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    for (label, by) in [
                        ("Par projet", GroupBy::Project),
                        ("Par statut", GroupBy::Status),
                    ] {
                        if ui.selectable_label(self.by == by, label).clicked() {
                            self.by = by;
                            self.stale = true;
                        }
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add_enabled(
                                !q.fetching,
                                egui::Button::new(
                                    RichText::new(ARROWS_CLOCKWISE).font(crate::theme::icon(14.0)),
                                )
                                .frame(false),
                            )
                            .on_hover_text("Rafraîchir")
                            .clicked()
                        {
                            cx.invalidate(KEY);
                            self.exists.clear();
                        }
                    });
                });
            });
        ui.add_space(4.0);
        if !tabs.is_empty() {
            egui::Frame::new()
                .inner_margin(egui::Margin::symmetric(12, 4))
                .show(ui, |ui| {
                    ui::section_label(ui, "Actives");
                    ui.add_space(2.0);
                    for tab in &tabs {
                        let dot_c = if tab.waiting {
                            t.running
                        } else if tab.alive {
                            t.success
                        } else if tab.exit == Some(0) {
                            t.ink_muted
                        } else {
                            t.failure
                        };
                        let (row_r, resp) = ui.allocate_exact_size(
                            egui::vec2(ui.available_width(), 28.0),
                            Sense::click(),
                        );
                        if tab.active {
                            ui.painter().rect_filled(row_r, 6.0, t.selected);
                            let bar = egui::Rect::from_min_size(
                                row_r.min + egui::vec2(0.0, 4.0),
                                egui::vec2(2.5, row_r.height() - 8.0),
                            );
                            ui.painter().rect_filled(bar, 1.5, t.accent);
                        } else if resp.hovered() {
                            ui.painter().rect_filled(row_r, 6.0, crate::theme::HOVER);
                        }
                        let cy = row_r.center().y;
                        ui.painter()
                            .circle_filled(egui::pos2(row_r.left() + 10.0, cy), 3.5, dot_c);
                        let xr = egui::Rect::from_center_size(
                            egui::pos2(row_r.right() - 12.0, cy),
                            egui::vec2(18.0, 18.0),
                        );
                        let xresp =
                            ui.interact(xr, ui.id().with(("act_x", tab.tab_id)), Sense::click());
                        if tab.active || resp.hovered() || xresp.hovered() {
                            if xresp.hovered() {
                                ui.painter().rect_filled(xr, 4.0, t.raised);
                            }
                            ui.painter().text(
                                xr.center(),
                                Align2::CENTER_CENTER,
                                "\u{00d7}",
                                egui::FontId::proportional(13.0),
                                if xresp.hovered() { t.ink } else { t.ink_muted },
                            );
                        }
                        let label_txt = if tab.provider.is_empty() {
                            tab.title.clone()
                        } else {
                            format!("[{}] {}", tab.provider, tab.title)
                        };
                        let avail_w = (xr.left() - (row_r.left() + 20.0) - 4.0).max(12.0);
                        let tg = galley(
                            ui,
                            &label_txt,
                            SIZE_BODY,
                            if tab.active { t.ink } else { t.ink_soft },
                            avail_w,
                        );
                        ui.painter().galley(
                            egui::pos2(row_r.left() + 20.0, cy - tg.size().y / 2.0),
                            tg,
                            if tab.active { t.ink } else { t.ink_soft },
                        );
                        if xresp.clicked() {
                            self.term.request_close_tab(tab.tab_id);
                        } else if resp.clicked() {
                            self.term.activate_tab(cx.ctx, tab.tab_id);
                        }
                        resp.on_hover_text(&label_txt);
                    }
                });
            ui.separator();
        }
        let mut acts = Vec::new();
        if ui::query_ui(ui, q, |ui, list| self.list(ui, &list.0, &mut acts)) {
            cx.invalidate(KEY);
        }
        for a in acts {
            self.apply(cx, a);
        }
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
                &format!("providers/{}/models", d.provider),
                &format!("/providers/{}/models", enc(&d.provider)),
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

    fn list(&mut self, ui: &mut Ui, sessions: &[ProviderSession], acts: &mut Vec<Act>) {
        let metas = self.metas.take().unwrap_or_default();
        let ptr = sessions.as_ptr() as usize ^ sessions.len();
        if self.stale || self.cache.as_ref().is_none_or(|c| c.ptr != ptr) {
            let groups = build(
                sessions,
                &metas,
                &self.running,
                &self.daemon_statuses,
                &self.q,
                self.filter,
                self.by,
            );
            self.cache = Some(Cache {
                ptr,
                lines: lines(&groups, &self.collapsed),
                counts: counts(sessions, &metas, &self.running, &self.daemon_statuses),
                groups,
            });
            self.stale = false;
        }
        let Some(cache) = self.cache.take() else {
            self.metas = Some(metas);
            return;
        };
        if sessions.is_empty() {
            ui::muted(ui, "Aucune session Claude interactive trouvée.");
        } else if cache.lines.is_empty() {
            ui::muted(ui, "Aucune session ne correspond.");
        }
        let now = now_ms();
        let heights: Vec<f32> = cache
            .lines
            .iter()
            .enumerate()
            .map(|(n, l)| match l {
                Line::Header(_) if n > 0 => ROW_H + HEAD_GAP,
                _ => ROW_H,
            })
            .collect();
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show_viewport(ui, |ui, vp| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let (mut y, mut skipped) = (0.0, 0.0);
                for (n, l) in cache.lines.iter().enumerate() {
                    let h = heights[n];
                    if y + h < vp.min.y || y > vp.max.y {
                        skipped += h;
                    } else {
                        if skipped > 0.0 {
                            ui.add_space(skipped);
                            skipped = 0.0;
                        }
                        match *l {
                            Line::Header(g) => self.header(ui, &cache.groups[g], h, acts),
                            Line::Row(i) => self.row(ui, &sessions[i], &metas, now, acts),
                        }
                    }
                    y += h;
                }
                if skipped > 0.0 {
                    ui.add_space(skipped);
                }
            });
        self.cache = Some(cache);
        self.metas = Some(metas);
    }

    fn header(&mut self, ui: &mut Ui, g: &Group, h: f32, acts: &mut Vec<Act>) {
        let t = crate::theme::get();
        let (full, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), h), Sense::hover());
        let rect = egui::Rect::from_min_max(
            egui::pos2(full.left() + 8.0, full.bottom() - ROW_H),
            egui::pos2(full.right() - 8.0, full.bottom()),
        );
        let id = ui.id().with(("hdr", &g.key));
        let r = ui.interact(rect, id, Sense::click());
        let by_project = self.by == GroupBy::Project;
        let hov = ui.rect_contains_pointer(rect);
        let p = ui.painter().clone();
        let cy = rect.center().y;
        let collapsed = self.collapsed.contains(&g.key);
        let mut x = rect.left() + 6.0;
        let caret = if collapsed { CARET_RIGHT } else { CARET_DOWN };
        p.text(
            egui::pos2(x, cy),
            Align2::LEFT_CENTER,
            caret,
            crate::theme::icon(12.0),
            t.ink_muted,
        );
        x += 18.0;
        if by_project {
            p.text(
                egui::pos2(x, cy),
                Align2::LEFT_CENTER,
                FOLDER,
                crate::theme::icon(14.0),
                t.ink_muted,
            );
        } else {
            let st = STATUSES.iter().find(|s| s.label() == g.key).copied();
            p.circle_filled(egui::pos2(x + 6.0, cy), 3.5, dot_color(st));
        }
        x += 22.0;
        let count = galley(
            ui,
            &g.items.len().to_string(),
            SIZE_SMALL,
            t.ink_muted,
            f32::INFINITY,
        );
        let max_name = (rect.right() - 36.0 - x - count.size().x - 6.0).max(20.0);
        let name = galley(ui, &g.title, 0.0, t.ink, max_name);
        let nw = name.size().x;
        p.galley(egui::pos2(x, cy - name.size().y / 2.0), name, t.ink);
        p.galley(
            egui::pos2(x + nw + 6.0, cy - count.size().y / 2.0),
            count,
            t.ink_muted,
        );
        let mut plus_clicked = false;
        if hov && by_project && !g.sub.is_empty() {
            let b = egui::Rect::from_center_size(
                egui::pos2(rect.right() - 16.0, cy),
                egui::vec2(24.0, 24.0),
            );
            let br = ui.interact(b, id.with("new"), Sense::click());
            if br.hovered() {
                p.rect_filled(b, crate::theme::RADIUS_BTN, crate::theme::HOVER);
            }
            p.text(
                b.center(),
                Align2::CENTER_CENTER,
                PLUS,
                crate::theme::icon(14.0),
                t.ink_soft,
            );
            plus_clicked = br.clicked();
            if plus_clicked {
                acts.push(Act::New {
                    cwd: g.sub.clone(),
                    title: g.title.clone(),
                });
            }
            br.on_hover_text("Nouvelle session");
        }
        if by_project {
            r.clone().on_hover_text(&g.sub);
        }
        if r.clicked() && !plus_clicked {
            acts.push(Act::Toggle(g.key.clone()));
        }
    }

    fn row(
        &mut self,
        ui: &mut Ui,
        s: &ProviderSession,
        metas: &Metas,
        now: f64,
        acts: &mut Vec<Act>,
    ) {
        let meta = metas.get(&s.id).cloned().unwrap_or_default();
        let eff_status = effective_status(&s.id, metas, &self.running, &self.daemon_statuses);
        let cwd = clean_cwd(&s.cwd).to_string();
        let title = title_of(s, metas);
        let th = crate::theme::get();
        let open = self.running.contains(&s.id);
        let (full, _) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), ROW_H), Sense::hover());
        let r = full.shrink2(egui::vec2(8.0, 0.0));
        let fill = egui::Rect::from_min_max(egui::pos2(r.left() + 14.0, r.top()), r.right_bottom());
        if self.rename.as_ref().is_some_and(|(id, _)| *id == s.id) {
            if let Some((_, buf)) = self.rename.as_mut() {
                let te = ui.put(
                    fill.shrink2(egui::vec2(4.0, 2.0)),
                    egui::TextEdit::singleline(buf),
                );
                te.request_focus();
                if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    self.rename = None;
                } else if te.lost_focus() {
                    acts.push(Act::Rename(s.id.clone(), buf.clone()));
                    self.rename = None;
                }
            }
            return;
        }
        let exists = *self
            .exists
            .entry(cwd.clone())
            .or_insert_with(|| !cwd.is_empty() && Path::new(&cwd).is_dir());
        let dot_hit = egui::Rect::from_center_size(
            egui::pos2(fill.left() + 11.0, fill.center().y),
            egui::vec2(16.0, ROW_H - 4.0),
        );
        let dot_resp = ui.interact(dot_hit, ui.id().with(("dot", &s.id)), Sense::click());
        let resp = ui.interact(fill, ui.id().with(("row", &s.id)), Sense::click());
        let hov = resp.hovered() || dot_resp.hovered();
        let p = ui.painter().clone();
        if hov || open {
            p.rect_filled(fill, 7, th.raised);
        }
        if open {
            p.rect_filled(
                egui::Rect::from_min_size(
                    fill.min + egui::vec2(0.0, 5.0),
                    egui::vec2(2.5, fill.height() - 10.0),
                ),
                1.5,
                th.accent,
            );
        }
        let cy = fill.center().y;
        p.circle_filled(
            egui::pos2(fill.left() + 11.0, cy),
            if dot_resp.hovered() { 4.5 } else { 3.5 },
            dot_color(eff_status),
        );
        let dot_pid = ui.make_persistent_id(("dot_menu", &s.id));
        if dot_resp.clicked() {
            ui.memory_mut(|m| m.toggle_popup(dot_pid));
        }
        egui::popup_below_widget(
            ui,
            dot_pid,
            &dot_resp,
            egui::PopupCloseBehavior::CloseOnClick,
            |ui| {
                for st in STATUSES {
                    if ui
                        .selectable_label(eff_status == Some(st), st.label())
                        .clicked()
                    {
                        acts.push(Act::Status(s.id.clone(), Some(st)));
                    }
                }
                if ui
                    .selectable_label(eff_status.is_none(), "sans statut")
                    .clicked()
                {
                    acts.push(Act::Status(s.id.clone(), None));
                }
            },
        );
        dot_resp.clone().on_hover_text(format!(
            "Statut : {} (cliquer pour changer)",
            eff_status.map_or("sans statut", |st| st.label())
        ));
        let ago_s = ago(&s.modified, now);
        let time = galley(
            ui,
            ago_s.trim_start_matches("il y a "),
            SIZE_SMALL,
            th.ink_muted,
            f32::INFINITY,
        );
        let mut right = fill.right() - 8.0 - time.size().x;
        p.galley(
            egui::pos2(right, cy - time.size().y / 2.0),
            time,
            th.ink_muted,
        );
        if in_worktree(&cwd) {
            right -= 18.0;
            p.text(
                egui::pos2(right + 14.0, cy),
                Align2::RIGHT_CENTER,
                GIT_BRANCH,
                crate::theme::icon(13.0),
                th.ink_muted,
            );
        }
        let pin_w = if meta.pinned { 18.0 } else { 0.0 };
        let tx = fill.left() + 24.0;
        let col = if hov || open { th.ink } else { th.ink_soft };
        let avail = right - 10.0 - pin_w - tx;
        if avail >= 12.0 {
            let tg = galley(ui, &title, SIZE_BODY, col, avail);
            let tw = tg.size().x;
            p.galley(egui::pos2(tx, cy - tg.size().y / 2.0), tg, col);
            if meta.pinned {
                p.text(
                    egui::pos2(tx + tw + 5.0, cy),
                    Align2::LEFT_CENTER,
                    PUSH_PIN,
                    crate::theme::icon(12.0),
                    th.ink_muted,
                );
            }
        }
        resp.context_menu(|ui| {
            for st in STATUSES {
                if ui.button(st.label()).clicked() {
                    acts.push(Act::Status(s.id.clone(), Some(st)));
                    ui.close_menu();
                }
            }
            if ui.button("sans statut").clicked() {
                acts.push(Act::Status(s.id.clone(), None));
                ui.close_menu();
            }
            ui.separator();
            if ui.button("Renommer").clicked() {
                self.rename = Some((s.id.clone(), title.clone()));
                ui.close_menu();
            }
            if meta.title.is_some() && ui.button("Titre d'origine").clicked() {
                acts.push(Act::Rename(s.id.clone(), String::new()));
                ui.close_menu();
            }
            let pin = if meta.pinned {
                "Désépingler"
            } else {
                "Épingler"
            };
            if ui.button(pin).clicked() {
                acts.push(Act::Pin(s.id.clone()));
                ui.close_menu();
            }
        });
        if resp.clicked() && !dot_resp.clicked() && exists {
            acts.push(Act::Resume {
                cwd: cwd.clone(),
                provider: s.provider.clone(),
                id: s.id.clone(),
                title: title.clone(),
            });
        }
        resp.on_hover_ui(|ui| {
            ui.set_max_width(420.0);
            ui.label(&title);
            ui.label(eff_status.map_or("sans statut", |st| st.label()));
            if let Some(b) = s.git_branch.as_deref().filter(|b| !b.is_empty()) {
                ui::muted(ui, &format!("branche {b}"));
            }
            ui::muted(ui, &cwd);
            if !exists {
                ui.colored_label(
                    Tone::Danger.color(),
                    "Le dossier de cette session n'existe plus",
                );
            }
            let mut m = vec![ago_s.clone()];
            m.extend(Some(s.provider.clone()).filter(|p| !p.is_empty()));
            m.extend(s.model.clone());
            m.extend(s.cost_usd.map(usd));
            ui::muted(ui, &m.join(" · "));
            let fp: String = s.first_prompt.chars().take(300).collect();
            if !fp.trim().is_empty() {
                ui.label(fp);
            }
        });
    }

    fn apply(&mut self, cx: &mut Cx, a: Act) {
        let (id, f): (String, MetaEdit) = match a {
            Act::Resume {
                cwd,
                provider,
                id,
                title,
            } => {
                if !self.term.activate_resume(cx.ctx, &id) {
                    self.term.open_resume(cx.ctx, &cwd, &provider, &id, &title);
                }
                self.mark_status(&id, Some(Status::EnCours));
                return;
            }
            Act::New { cwd, title } => {
                self.term.open_new(cx.ctx, &cwd, &title);
                if let Some(sid) = self
                    .term
                    .tab_infos()
                    .last()
                    .and_then(|t| t.session_id.clone())
                {
                    self.mark_status(&sid, Some(Status::EnCours));
                }
                return;
            }
            Act::Toggle(k) => {
                if !self.collapsed.remove(&k) {
                    self.collapsed.insert(k);
                }
                self.stale = true;
                return;
            }
            Act::Status(id, st) => (id, Box::new(move |m| m.status = st)),
            Act::Pin(id) => (id, Box::new(|m| m.pinned = !m.pinned)),
            Act::Rename(id, t) => (
                id,
                Box::new(move |m| m.title = Some(t.trim().to_string()).filter(|t| !t.is_empty())),
            ),
        };
        self.metas = Some(Metas::update(&crate::config::sibling(FILE), &id, f));
        self.stale = true;
    }
}

/// Pill-shaped filter chip; active = accent soft fill.
fn chip(ui: &mut Ui, on: bool, label: &str) -> bool {
    let t = crate::theme::get();
    let (fg, fill, stroke) = if on {
        (
            t.accent,
            crate::theme::alpha(t.accent, 36),
            egui::Color32::TRANSPARENT,
        )
    } else {
        (t.ink_soft, egui::Color32::TRANSPARENT, t.line_strong)
    };
    ui.add(
        egui::Button::new(
            RichText::new(label)
                .font(crate::theme::medium(12.0))
                .color(fg),
        )
        .fill(fill)
        .stroke(egui::Stroke::new(1.0, stroke))
        .corner_radius(99)
        .min_size(egui::vec2(0.0, 24.0)),
    )
    .clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chat(id: &str, kind: &str, provider: Option<&str>) -> SessionRow {
        SessionRow {
            provider_session_id: Some(id.into()),
            cwd: Some("D:/game".into()),
            title: Some("hello".into()),
            ended_at: Some("2026-12-06T10:00:00Z".into()),
            provider: provider.map(Into::into),
            origin: Some(crate::api::types::SessionOrigin {
                kind: kind.into(),
                label: None,
            }),
            ..SessionRow::default()
        }
    }

    #[test]
    fn studio_chats_join_the_transcripts_without_duplicates() {
        let files = vec![s("on-disk", "D:/game", "a", "2026-12-01T00:00:00Z")];
        let rows = vec![
            chat("phone", STUDIO_CHAT, None),
            chat("on-disk", STUDIO_CHAT, None),
            chat("pipeline", "stage", None),
            chat("gemini", STUDIO_CHAT, Some("gemini")),
        ];
        let merged = with_studio_chats(&files, &rows);
        let ids: Vec<&str> = merged.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids, ["phone", "gemini", "on-disk"]);
        assert_eq!(merged[0].first_prompt, "hello");
        assert_eq!(merged[0].entrypoint, STUDIO_CHAT);
        assert_eq!(merged[0].provider, CLAUDE_PROVIDER);
        assert_eq!(merged[1].provider, "gemini");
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
    fn ids(g: &Group, d: &[ProviderSession]) -> Vec<String> {
        g.items.iter().map(|&i| d[i].id.clone()).collect()
    }
    fn total(g: &[Group]) -> usize {
        g.iter().map(|g| g.items.len()).sum()
    }

    fn build_plain(
        sessions: &[ProviderSession],
        metas: &Metas,
        q: &str,
        filter: Filter,
        by: GroupBy,
    ) -> Vec<Group> {
        build(
            sessions,
            metas,
            &HashSet::new(),
            &HashMap::new(),
            q,
            filter,
            by,
        )
    }

    #[test]
    fn worktree_sessions_group_under_repo_root() {
        let r = project_root;
        assert_eq!(
            r("D:\\AIDP\\.claude\\worktrees\\aidp-desk-redesign-cff5bd"),
            "D:\\AIDP"
        );
        assert_eq!(r("D:\\AIDP\\.CLAUDE\\worktrees\\x\\sub"), "D:\\AIDP");
        assert_eq!(r("D:/AIDP/.claude/worktrees/x"), "D:/AIDP");
        assert_eq!(r("D:\\p\\alpha"), "D:\\p\\alpha");
        assert!(in_worktree("D:\\AIDP\\.claude\\worktrees\\x") && !in_worktree("D:\\AIDP\\"));
        let d = vec![
            s("a", "D:\\AIDP", "x", "2026-01-01"),
            s("b", "d:/aidp/.claude/worktrees/w1", "y", "2026-01-02"),
            s("c", "D:\\AIDP\\", "z", "2026-01-03"),
        ];
        let g = build_plain(&d, &Metas::default(), "", Filter::All, GroupBy::Project);
        assert_eq!(
            (g.len(), g[0].items.len(), g[0].title.as_str()),
            (1, 3, "AIDP")
        );
    }

    #[test]
    fn branch_names() {
        assert!(branch_ok("claude/ab12"));
        assert!(!branch_ok(" ") && !branch_ok("a b") && !branch_ok("-x") && !branch_ok("a..b"));
    }

    #[test]
    fn search_matches_title_prompt_cwd_branch() {
        let d = data();
        let m = Metas::default();
        let n = |q| total(&build_plain(&d, &m, q, Filter::All, GroupBy::Project));
        assert_eq!(
            (n("BUG"), n("beta"), n("main"), n("zzz"), n("")),
            (1, 1, 3, 0, 3)
        );
        let mut m2 = Metas::default();
        m2.edit("a", |x| x.title = Some("Zéphyr".into()));
        assert_eq!(
            build_plain(&d, &m2, "zephyr", Filter::All, GroupBy::Project).len(),
            1
        );
    }

    #[test]
    fn archived_hidden_unless_selected() {
        let d = data();
        let mut m = Metas::default();
        m.edit("a", |x| x.status = Some(Status::Archive));
        m.edit("b", |x| x.status = Some(Status::Termine));
        let n = |f| total(&build_plain(&d, &m, "", f, GroupBy::Project));
        assert_eq!(n(Filter::All), 2);
        assert_eq!(n(Filter::Is(Status::Archive)), 1);
        assert_eq!(n(Filter::Is(Status::Termine)), 1);
        assert_eq!(n(Filter::Unset), 1);
        assert_eq!(
            counts(&d, &m, &HashSet::new(), &HashMap::new()),
            [2, 0, 0, 1, 1, 1]
        );
    }

    #[test]
    fn pinned_first_then_newest_and_group_order() {
        let d = data();
        let mut m = Metas::default();
        let g = build_plain(&d, &m, "", Filter::All, GroupBy::Project);
        assert_eq!(
            (g[0].title.as_str(), g[1].title.as_str()),
            ("beta", "alpha")
        );
        assert_eq!(ids(&g[1], &d), ["c", "a"]);
        m.edit("a", |x| x.pinned = true);
        let g = build_plain(&d, &m, "", Filter::All, GroupBy::Project);
        assert_eq!(ids(&g[1], &d), ["a", "c"]);
        assert_eq!(g[1].sub, "D:\\p\\alpha");
    }

    #[test]
    fn group_by_status_order() {
        let d = data();
        let mut m = Metas::default();
        m.edit("a", |x| x.status = Some(Status::Termine));
        m.edit("b", |x| x.status = Some(Status::EnCours));
        let g = build_plain(&d, &m, "", Filter::All, GroupBy::Status);
        let t: Vec<_> = g.iter().map(|g| g.title.as_str()).collect();
        assert_eq!(t, ["en cours", "terminé", "Sans statut"]);
    }

    #[test]
    fn lines_skip_collapsed_rows() {
        let d = data();
        let g = build_plain(&d, &Metas::default(), "", Filter::All, GroupBy::Project);
        assert_eq!(lines(&g, &HashSet::new()).len(), 5);
        let c: HashSet<String> = [g[1].key.clone()].into();
        assert_eq!(
            lines(&g, &c),
            [Line::Header(0), Line::Row(1), Line::Header(1)]
        );
    }

    #[test]
    fn titles_and_dates() {
        let d = data();
        let mut m = Metas::default();
        assert_eq!(title_of(&d[1], &m), "add feature");
        m.edit("b", |x| x.title = Some("Mon titre".into()));
        assert_eq!(title_of(&d[1], &m), "Mon titre");
        assert_eq!(project_name("D:\\p\\alpha\\"), "alpha");
        assert_eq!(project_name(""), "(sans dossier)");
        assert_eq!(ago("nope", 0.0), "—");
        let t = parse_rfc3339("2026-01-01T10:00:00Z").unwrap();
        assert_eq!(
            ago("2026-01-01T10:00:00Z", t + 5.0 * 60_000.0),
            "il y a 5 min"
        );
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
        let d = data();
        let g = build_plain(&d, &m, "", Filter::All, GroupBy::Project);
        assert_eq!(total(&g), 3, "unknown id ignored");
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
