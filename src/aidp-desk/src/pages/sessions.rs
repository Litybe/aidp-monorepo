//! « Sessions »: past interactive Claude Code sessions (`GET /api/claude-sessions`), grouped by project, with
//! local metadata (status, pin, custom title) kept in `aidp-desk-sessions.json` next to the desk config.
//! Filtering / grouping / sorting are pure functions rebuilt only when an input changes, never per row per frame.
use crate::api::types::List;
use crate::cx::Cx;
use crate::format::{now_ms, parse_rfc3339, relative, usd};
use crate::nav::TermRequest;
use crate::palette::matches;
use crate::ui::{self, Tone};
use egui::{Align, Layout, RichText, Ui};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

const KEY: &str = "claude-sessions";
const FILE: &str = "aidp-desk-sessions.json";
const ROW_H: f32 = 40.0;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ClaudeSession {
    pub id: String,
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
    fn tone(self) -> Tone {
        match self {
            Status::EnCours => Tone::Warn,
            Status::AReprendre => Tone::Accent,
            Status::Termine => Tone::Ok,
            Status::Archive => Tone::Muted,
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

/// Sessions per filter chip, in `FILTERS` order.
pub fn counts(sessions: &[ClaudeSession], metas: &Metas) -> [usize; 6] {
    FILTERS.map(|(f, _)| {
        sessions
            .iter()
            .filter(|s| passes(f, status_of(metas, &s.id)))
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
pub fn title_of(s: &ClaudeSession, metas: &Metas) -> String {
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
    sessions: &[ClaudeSession],
    metas: &Metas,
    q: &str,
    filter: Filter,
    by: GroupBy,
) -> Vec<Group> {
    let mut idx: Vec<usize> = (0..sessions.len())
        .filter(|&i| {
            let s = &sessions[i];
            passes(filter, status_of(metas, &s.id))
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
                let c = clean_cwd(&s.cwd);
                (c.to_string(), project_name(c), c.to_string())
            }
            GroupBy::Status => {
                let l = status_of(metas, &s.id).map_or("Sans statut", |st| st.label());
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

enum Act {
    Resume {
        cwd: String,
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

pub struct SessionsPage {
    q: String,
    filter: Filter,
    by: GroupBy,
    collapsed: HashSet<String>,
    metas: Option<Metas>,
    cache: Option<Cache>,
    stale: bool,
    rename: Option<(String, String)>,
    exists: HashMap<String, bool>,
}

impl Default for SessionsPage {
    fn default() -> Self {
        SessionsPage {
            q: String::new(),
            filter: Filter::All,
            by: GroupBy::Project,
            collapsed: HashSet::new(),
            metas: None,
            cache: None,
            stale: true,
            rename: None,
            exists: HashMap::new(),
        }
    }
}

impl SessionsPage {
    pub fn ui(&mut self, ui: &mut Ui, cx: &mut Cx) {
        ui::page_title(ui, "Sessions");
        if self.metas.is_none() {
            self.metas = Some(Metas::load(&crate::config::sibling(FILE)));
        }
        let q = cx.get::<List<ClaudeSession>>(KEY, "/claude-sessions");
        ui.horizontal_wrapped(|ui| {
            if ui::search_field(ui, &mut self.q, "Titre, prompt, dossier, branche", 240.0).changed()
            {
                self.stale = true;
            }
            for (label, by) in [
                ("Par projet", GroupBy::Project),
                ("Par statut", GroupBy::Status),
            ] {
                if ui.selectable_label(self.by == by, label).clicked() {
                    self.by = by;
                    self.stale = true;
                }
            }
            if ui
                .add_enabled(!q.fetching, egui::Button::new("Rafraîchir"))
                .clicked()
            {
                cx.invalidate(KEY);
                self.exists.clear();
            }
        });
        let counts = self.cache.as_ref().map(|c| c.counts).unwrap_or_default();
        ui.horizontal_wrapped(|ui| {
            for (i, (f, label)) in FILTERS.iter().enumerate() {
                if ui
                    .selectable_label(self.filter == *f, format!("{label} {}", counts[i]))
                    .clicked()
                {
                    self.filter = *f;
                    self.stale = true;
                }
            }
        });
        ui.add_space(4.0);
        let mut acts = Vec::new();
        if ui::query_ui(ui, &q, |ui, list| self.list(ui, &list.0, &mut acts)) {
            cx.invalidate(KEY);
        }
        for a in acts {
            self.apply(cx, a);
        }
    }

    fn list(&mut self, ui: &mut Ui, sessions: &[ClaudeSession], acts: &mut Vec<Act>) {
        let metas = self.metas.take().unwrap_or_default();
        let ptr = sessions.as_ptr() as usize ^ sessions.len();
        if self.stale || self.cache.as_ref().is_none_or(|c| c.ptr != ptr) {
            let groups = build(sessions, &metas, &self.q, self.filter, self.by);
            self.cache = Some(Cache {
                ptr,
                lines: lines(&groups, &self.collapsed),
                counts: counts(sessions, &metas),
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
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show_rows(ui, ROW_H, cache.lines.len(), |ui, range| {
                for l in &cache.lines[range] {
                    let w = ui.available_width();
                    ui.allocate_ui_with_layout(
                        egui::vec2(w, ROW_H),
                        Layout::right_to_left(Align::Center),
                        |ui| match *l {
                            Line::Header(g) => self.header(ui, &cache.groups[g], acts),
                            Line::Row(i) => self.row(ui, &sessions[i], &metas, now, acts),
                        },
                    );
                }
            });
        self.cache = Some(cache);
        self.metas = Some(metas);
    }

    fn header(&mut self, ui: &mut Ui, g: &Group, acts: &mut Vec<Act>) {
        if self.by == GroupBy::Project
            && !g.key.is_empty()
            && ui.button("Nouvelle session").clicked()
        {
            acts.push(Act::New {
                cwd: g.key.clone(),
                title: g.title.clone(),
            });
        }
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            let arrow = if self.collapsed.contains(&g.key) {
                "\u{25b8}"
            } else {
                "\u{25be}"
            };
            let r = ui.add(
                egui::Label::new(RichText::new(format!("{arrow} {}", g.title)).strong())
                    .sense(egui::Sense::click()),
            );
            if r.clicked() {
                acts.push(Act::Toggle(g.key.clone()));
            }
            ui::count_pill(ui, g.items.len());
            if !g.sub.is_empty() {
                let t = RichText::new(&g.sub)
                    .small()
                    .color(crate::theme::get().ink_muted);
                ui.add(egui::Label::new(t).truncate());
            }
        });
    }

    fn row(
        &mut self,
        ui: &mut Ui,
        s: &ClaudeSession,
        metas: &Metas,
        now: f64,
        acts: &mut Vec<Act>,
    ) {
        let meta = metas.get(&s.id).cloned().unwrap_or_default();
        let cwd = clean_cwd(&s.cwd).to_string();
        let title = title_of(s, metas);
        ui.menu_button("\u{22ef}", |ui| {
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
        });
        if ui
            .selectable_label(meta.pinned, "\u{2605}")
            .on_hover_text("Épingler en tête du groupe")
            .clicked()
        {
            acts.push(Act::Pin(s.id.clone()));
        }
        let exists = *self
            .exists
            .entry(cwd.clone())
            .or_insert_with(|| !cwd.is_empty() && Path::new(&cwd).is_dir());
        if ui
            .add_enabled(exists, egui::Button::new("Reprendre"))
            .on_disabled_hover_text("Le dossier de cette session n'existe plus")
            .on_hover_text(format!("claude --resume {}", s.id))
            .clicked()
        {
            acts.push(Act::Resume {
                cwd,
                id: s.id.clone(),
                title: title.clone(),
            });
        }
        if let Some(st) = meta.status {
            ui::pill(ui, st.label(), st.tone());
        }
        let ep = if s.entrypoint == "claude-desktop" {
            "desktop"
        } else {
            "cli"
        };
        ui::pill(ui, ep, Tone::Muted);
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            ui.vertical(|ui| {
                let renaming = self.rename.as_mut().filter(|(id, _)| *id == s.id);
                if let Some((_, buf)) = renaming {
                    let r = ui.add(egui::TextEdit::singleline(buf).desired_width(f32::INFINITY));
                    r.request_focus();
                    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                        self.rename = None;
                    } else if r.lost_focus() {
                        acts.push(Act::Rename(s.id.clone(), buf.clone()));
                        self.rename = None;
                    }
                } else {
                    ui.add(egui::Label::new(RichText::new(&title).strong()).truncate());
                }
                let mut parts = vec![
                    s.git_branch.clone().unwrap_or_default(),
                    ago(&s.modified, now),
                ];
                parts.extend(s.cost_usd.map(usd));
                parts.extend(s.model.clone());
                parts.retain(|p| !p.is_empty());
                let t = RichText::new(parts.join(" · "))
                    .small()
                    .color(crate::theme::get().ink_muted);
                ui.add(egui::Label::new(t).truncate());
            });
        });
    }

    fn apply(&mut self, cx: &mut Cx, a: Act) {
        let (id, f): (String, Box<dyn FnOnce(&mut Meta)>) = match a {
            Act::Resume { cwd, id, title } => {
                cx.open_terminal_beside(TermRequest::Resume { cwd, id, title });
                return;
            }
            Act::New { cwd, title } => {
                cx.open_terminal_beside(TermRequest::Claude { cwd, title });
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

#[cfg(test)]
mod tests {
    use super::*;

    fn s(id: &str, cwd: &str, prompt: &str, modified: &str) -> ClaudeSession {
        ClaudeSession {
            id: id.into(),
            cwd: cwd.into(),
            first_prompt: prompt.into(),
            modified: modified.into(),
            git_branch: Some("main".into()),
            ..Default::default()
        }
    }
    fn data() -> Vec<ClaudeSession> {
        vec![
            s("a", "D:\\p\\alpha", "fix the bug", "2026-01-03"),
            s("b", "D:\\p\\beta", "add feature\nsecond line", "2026-01-05"),
            s("c", "D:\\p\\alpha", "refactor", "2026-01-04"),
        ]
    }
    fn ids(g: &Group, d: &[ClaudeSession]) -> Vec<String> {
        g.items.iter().map(|&i| d[i].id.clone()).collect()
    }
    fn total(g: &[Group]) -> usize {
        g.iter().map(|g| g.items.len()).sum()
    }

    #[test]
    fn search_matches_title_prompt_cwd_branch() {
        let d = data();
        let m = Metas::default();
        let n = |q| total(&build(&d, &m, q, Filter::All, GroupBy::Project));
        assert_eq!(
            (n("BUG"), n("beta"), n("main"), n("zzz"), n("")),
            (1, 1, 3, 0, 3)
        );
        let mut m2 = Metas::default();
        m2.edit("a", |x| x.title = Some("Zéphyr".into()));
        assert_eq!(
            build(&d, &m2, "zephyr", Filter::All, GroupBy::Project).len(),
            1
        );
    }

    #[test]
    fn archived_hidden_unless_selected() {
        let d = data();
        let mut m = Metas::default();
        m.edit("a", |x| x.status = Some(Status::Archive));
        m.edit("b", |x| x.status = Some(Status::Termine));
        let n = |f| total(&build(&d, &m, "", f, GroupBy::Project));
        assert_eq!(n(Filter::All), 2);
        assert_eq!(n(Filter::Is(Status::Archive)), 1);
        assert_eq!(n(Filter::Is(Status::Termine)), 1);
        assert_eq!(n(Filter::Unset), 1);
        assert_eq!(counts(&d, &m), [2, 0, 0, 1, 1, 1]);
    }

    #[test]
    fn pinned_first_then_newest_and_group_order() {
        let d = data();
        let mut m = Metas::default();
        let g = build(&d, &m, "", Filter::All, GroupBy::Project);
        assert_eq!(
            (g[0].title.as_str(), g[1].title.as_str()),
            ("beta", "alpha")
        );
        assert_eq!(ids(&g[1], &d), ["c", "a"]);
        m.edit("a", |x| x.pinned = true);
        let g = build(&d, &m, "", Filter::All, GroupBy::Project);
        assert_eq!(ids(&g[1], &d), ["a", "c"]);
        assert_eq!(g[1].sub, "D:\\p\\alpha");
    }

    #[test]
    fn group_by_status_order() {
        let d = data();
        let mut m = Metas::default();
        m.edit("a", |x| x.status = Some(Status::Termine));
        m.edit("b", |x| x.status = Some(Status::EnCours));
        let g = build(&d, &m, "", Filter::All, GroupBy::Status);
        let t: Vec<_> = g.iter().map(|g| g.title.as_str()).collect();
        assert_eq!(t, ["en cours", "terminé", "Sans statut"]);
    }

    #[test]
    fn lines_skip_collapsed_rows() {
        let d = data();
        let g = build(&d, &Metas::default(), "", Filter::All, GroupBy::Project);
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
        let g = build(&d, &m, "", Filter::All, GroupBy::Project);
        assert_eq!(total(&g), 3, "unknown id ignored");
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
    fn gateway_payload_deserialises() {
        let j = r#"{"items":[
          {"id":"1","cwd":"D:/p","gitBranch":null,"firstPrompt":"hi","started":null,"modified":"2026-01-01T10:00:00Z","entrypoint":"cli","costUsd":null,"model":null},
          {"id":"2","cwd":"D:/q","gitBranch":"main","firstPrompt":"yo","started":"2026-01-01T09:00:00Z","modified":"2026-01-02T10:00:00Z","entrypoint":"claude-desktop","costUsd":1.5,"model":"opus"}]}"#;
        let l: List<ClaudeSession> = serde_json::from_str(j).unwrap();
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
