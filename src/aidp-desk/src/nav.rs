//! Navigation state: current route + back stack for drill-down routes (`Issue(key)`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Route {
    Home,
    Board,
    Agents,
    Sessions,
    Issue(String),
    Inbox,
    Unity,
    Budget,
    Memory,
    Art,
    Settings,
}

pub struct NavItem {
    pub route: Route,
    pub label: &'static str,
    /// Second key of the `g` chord (`g b` opens the board); None: no chord.
    pub key: Option<char>,
}

/// Every page, in order; the chord table and the palette are read from the same list. The sidebar shows only some.
pub const NAV_ITEMS: [NavItem; 10] = [
    NavItem {
        route: Route::Home,
        label: "Accueil",
        key: Some('h'),
    },
    NavItem {
        route: Route::Board,
        label: "Board",
        key: Some('b'),
    },
    NavItem {
        route: Route::Agents,
        label: "Agents",
        key: Some('g'),
    },
    NavItem {
        route: Route::Sessions,
        label: "Sessions",
        key: Some('e'),
    },
    NavItem {
        route: Route::Inbox,
        label: "À toi",
        key: Some('i'),
    },
    NavItem {
        route: Route::Unity,
        label: "Unity",
        key: Some('u'),
    },
    NavItem {
        route: Route::Budget,
        label: "Budget",
        key: Some('$'),
    },
    NavItem {
        route: Route::Memory,
        label: "Mémoire",
        key: Some('m'),
    },
    NavItem {
        route: Route::Art,
        label: "Art",
        key: Some('a'),
    },
    NavItem {
        route: Route::Settings,
        label: "Configuration",
        key: Some('s'),
    },
];

impl Route {
    /// Sidebar entry that stays highlighted for this route (an issue belongs to the board).
    pub fn section(&self) -> Route {
        match self {
            Route::Issue(_) => Route::Board,
            r if r.in_config() => Route::Settings,
            r => r.clone(),
        }
    }
    /// Pages reached from the « Configuration » tabs rather than from the sidebar.
    pub fn in_config(&self) -> bool {
        matches!(
            self,
            Route::Agents | Route::Unity | Route::Budget | Route::Memory | Route::Art
        )
    }
    /// Persisted form: the label (`Board`), or `issue:<key>`.
    pub fn to_pref(&self) -> String {
        match self {
            Route::Issue(k) => format!("issue:{k}"),
            r => r.title(),
        }
    }
    /// Inverse of `to_pref`; anything unknown is the board (`Terminal`, a removed page, is Sessions).
    pub fn from_pref(s: &str) -> Route {
        match s.strip_prefix("issue:") {
            Some(k) if !k.is_empty() => Route::Issue(k.to_string()),
            _ if s == "Terminal" => Route::Sessions,
            _ if s == "Inbox" => Route::Inbox,
            _ if s == "Réglages" => Route::Settings,
            _ => NAV_ITEMS
                .iter()
                .find(|i| i.label == s)
                .map_or(Route::Board, |i| i.route.clone()),
        }
    }
    pub fn title(&self) -> String {
        match self {
            Route::Issue(k) => match split_pr(k) {
                (b, true) => format!("{b} · PR"),
                (b, false) => b.to_string(),
            },
            r => NAV_ITEMS
                .iter()
                .find(|i| i.route == *r)
                .map_or("", |i| i.label)
                .to_string(),
        }
    }
}

/// `KEY#pr` -> (`KEY`, true). The suffix keeps saved routes (`issue:KEY`) loadable.
pub fn split_pr(k: &str) -> (&str, bool) {
    k.strip_suffix("#pr").map_or((k, false), |b| (b, true))
}

/// A session to open, left by another page for the Sessions page to pick up.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SessionRequest {
    /// A PowerShell tab; `input` is typed into it once open.
    Shell { input: Option<String> },
    Resume {
        cwd: String,
        /// Provider that owns the session; empty = Claude.
        provider: String,
        id: String,
        title: String,
    },
    /// A headless Studio/phone chat: its graphic view replays and follows daemon session `daemon` (a PTY resume of a
    /// headless session may be refused by the CLI, and the session may still be running).
    Follow {
        cwd: String,
        /// Provider that owns the session; empty = Claude.
        provider: String,
        id: String,
        daemon: String,
        title: String,
    },
    /// A Claude tab opened at once, started when daemon action `action` answers with the worktree `path`.
    ClaudePending { action: String, title: String },
    /// An open tab to bring forward.
    Tab(u64),
    /// The « Nouvelle session » dialog.
    New,
}

pub struct Nav {
    pub route: Route,
    back: Vec<Route>,
    forward: Vec<Route>,
    /// Reversible app actions (Ctrl+Z / Ctrl+Y outside text fields).
    pub hist: crate::undo::History<crate::undo::Op>,
    /// Undo (`false`) or redo (`true`) asked, replayed by the Sessions page with its `Cx`.
    pub pending_hist: Option<bool>,
    pub pending_session: Option<SessionRequest>,
    /// A pin / rename / manual status edit from the sidebar, for the Sessions page to apply.
    pub pending_meta: Option<(String, crate::pages::sessions::MetaAct)>,
}

const MAX_BACK: usize = 32;

impl Default for Nav {
    fn default() -> Self {
        Nav {
            route: Route::Home,
            back: Vec::new(),
            forward: Vec::new(),
            hist: Default::default(),
            pending_hist: None,
            pending_session: None,
            pending_meta: None,
        }
    }
}

impl Nav {
    /// Top-level navigation (sidebar, chord): clears the back stack.
    pub fn go(&mut self, route: Route) {
        self.back.clear();
        self.forward.clear();
        self.route = route;
    }
    /// Drill-down: remembers the current route so `back()` returns to it.
    pub fn push(&mut self, route: Route) {
        if self.route == route {
            return;
        }
        self.forward.clear();
        if self.back.len() == MAX_BACK {
            self.back.remove(0);
        }
        self.back.push(std::mem::replace(&mut self.route, route));
    }
    pub fn open_issue(&mut self, key: &str) {
        self.push(Route::Issue(key.to_string()));
    }
    pub fn can_back(&self) -> bool {
        !self.back.is_empty()
    }
    pub fn back(&mut self) {
        if let Some(r) = self.back.pop() {
            self.forward.push(std::mem::replace(&mut self.route, r));
        }
    }
    pub fn forward(&mut self) {
        if let Some(r) = self.forward.pop() {
            self.back.push(std::mem::replace(&mut self.route, r));
        }
    }
    pub fn issue_key(&self) -> Option<&str> {
        match &self.route {
            Route::Issue(k) => Some(split_pr(k).0),
            _ => None,
        }
    }
    /// True for an issue route opened on its PR tab alone (`KEY#pr`).
    pub fn issue_pr_only(&self) -> bool {
        matches!(&self.route, Route::Issue(k) if split_pr(k).1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn issue_back() {
        let mut n = Nav::default();
        n.go(Route::Board);
        n.open_issue("GH-1");
        assert_eq!(
            (n.issue_key(), n.route.section()),
            (Some("GH-1"), Route::Board)
        );
        n.open_issue("GH-2");
        n.back();
        assert_eq!(n.issue_key(), Some("GH-1"));
        n.back();
        assert_eq!(n.route, Route::Board);
        assert!(!n.can_back());
        n.open_issue("X");
        n.go(Route::Inbox);
        assert!(!n.can_back());
    }

    #[test]
    fn back_forward() {
        let mut n = Nav::default();
        n.go(Route::Board);
        n.open_issue("X");
        n.open_issue("Y");
        n.back();
        n.back();
        assert_eq!(n.route, Route::Board);
        n.forward();
        assert_eq!(n.route, Route::Issue("X".into()));
        n.forward();
        assert_eq!(n.route, Route::Issue("Y".into()));
        n.forward();
        assert_eq!(n.route, Route::Issue("Y".into()), "nothing ahead");
        n.back();
        n.open_issue("Z");
        n.forward();
        assert_eq!(n.route, Route::Issue("Z".into()), "new nav empties forward");
        n.back();
        n.go(Route::Inbox);
        n.forward();
        assert_eq!(n.route, Route::Inbox, "go empties both");
    }
}
