//! Navigation state: current route + back stack for drill-down routes (`Issue(key)`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Route {
    Home,
    Board,
    Agents,
    Issue(String),
    Inbox,
    Unity,
    Budget,
    Memory,
    Art,
    Settings,
    Terminal,
}

pub struct NavItem {
    pub route: Route,
    pub label: &'static str,
    /// Second key of the `g` chord (`g b` opens the board); None: no chord.
    pub key: Option<char>,
}

/// The sidebar, in order; the chord table is read from the same list.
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
        route: Route::Inbox,
        label: "Inbox",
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
        label: "Réglages",
        key: Some('s'),
    },
    NavItem {
        route: Route::Terminal,
        label: "Terminal",
        key: None,
    },
];

impl Route {
    /// Sidebar entry that stays highlighted for this route (an issue belongs to the board).
    pub fn section(&self) -> Route {
        match self {
            Route::Issue(_) => Route::Board,
            r => r.clone(),
        }
    }
    /// Persisted form: the label (`Board`), or `issue:<key>`.
    pub fn to_pref(&self) -> String {
        match self {
            Route::Issue(k) => format!("issue:{k}"),
            r => r.title(),
        }
    }
    /// Inverse of `to_pref`; anything unknown is the board.
    pub fn from_pref(s: &str) -> Route {
        match s.strip_prefix("issue:") {
            Some(k) if !k.is_empty() => Route::Issue(k.to_string()),
            _ => NAV_ITEMS
                .iter()
                .find(|i| i.label == s)
                .map_or(Route::Board, |i| i.route.clone()),
        }
    }
    pub fn title(&self) -> String {
        match self {
            Route::Issue(k) => k.clone(),
            r => NAV_ITEMS
                .iter()
                .find(|i| i.route == *r)
                .map_or("", |i| i.label)
                .to_string(),
        }
    }
}

/// A terminal to open, left by another page for the Terminal page to pick up.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TermRequest {
    /// A PowerShell tab; `input` is typed into it once open.
    Shell { input: Option<String> },
    Resume {
        cwd: String,
        id: String,
        title: String,
    },
    /// A new Claude session in `cwd`.
    Claude { cwd: String, title: String },
}

pub struct Nav {
    pub route: Route,
    back: Vec<Route>,
    pub pending_terminal: Option<TermRequest>,
}

const MAX_BACK: usize = 32;

impl Default for Nav {
    fn default() -> Self {
        Nav {
            route: Route::Home,
            back: Vec::new(),
            pending_terminal: None,
        }
    }
}

impl Nav {
    /// Top-level navigation (sidebar, chord): clears the back stack.
    pub fn go(&mut self, route: Route) {
        self.back.clear();
        self.route = route;
    }
    /// Drill-down: remembers the current route so `back()` returns to it.
    pub fn push(&mut self, route: Route) {
        if self.route == route {
            return;
        }
        if self.back.len() == MAX_BACK {
            self.back.remove(0);
        }
        self.back.push(std::mem::replace(&mut self.route, route));
    }
    pub fn open_issue(&mut self, key: &str) {
        self.push(Route::Issue(key.to_string()));
    }
    /// Opens the Terminal page and queues `req` for it.
    pub fn open_terminal(&mut self, req: TermRequest) {
        self.pending_terminal = Some(req);
        self.go(Route::Terminal);
    }
    pub fn can_back(&self) -> bool {
        !self.back.is_empty()
    }
    pub fn back(&mut self) {
        if let Some(r) = self.back.pop() {
            self.route = r;
        }
    }
    pub fn issue_key(&self) -> Option<&str> {
        match &self.route {
            Route::Issue(k) => Some(k),
            _ => None,
        }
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
}
