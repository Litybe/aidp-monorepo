//! Pure board logic, ported from `aidp-studio/src/pages/board/columns.ts`.
use crate::api::types::Ticket;
use crate::ui::Tone;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Col {
    Triage,
    Ready,
    Queued,
    Realisation,
    Review,
    ToTest,
    Test,
    Merge,
    Blocked,
}

/// The nine columns, left to right (done tickets are not on the board).
pub const COLUMNS: [(Col, &str); 9] = [
    (Col::Triage, "Triage"),
    (Col::Ready, "Prêtes"),
    (Col::Queued, "En file"),
    (Col::Realisation, "Réalisation"),
    (Col::Review, "Revue"),
    (Col::ToTest, "À tester"),
    (Col::Test, "Test Unity"),
    (Col::Merge, "À merger"),
    (Col::Blocked, "Bloquées"),
];

impl Col {
    pub fn index(self) -> usize {
        COLUMNS.iter().position(|(c, _)| *c == self).unwrap_or(0)
    }
    pub fn tone(self) -> Tone {
        match self {
            Col::Triage => Tone::Muted,
            Col::Ready | Col::Queued => Tone::Accent,
            Col::Realisation | Col::Review => Tone::Human,
            Col::ToTest | Col::Test => Tone::Warn,
            Col::Merge => Tone::Ok,
            Col::Blocked => Tone::Danger,
        }
    }
}

fn has(t: &Ticket, label: &str) -> bool {
    t.labels.iter().any(|l| l == label)
}

pub fn blocked_reason(t: &Ticket) -> Option<String> {
    if let Some(r) = t
        .blocked_reason_snake
        .as_ref()
        .or(t.blocked_reason.as_ref())
        .filter(|r| !r.is_empty())
    {
        return Some(r.clone());
    }
    // JS `status.split(/:\s*/, 2)[1]`: the text between the first and the second colon.
    let (_, rest) = t.status.split_once(':')?;
    let reason = rest.trim_start().split(':').next().unwrap_or("");
    (!reason.is_empty()).then(|| reason.to_string())
}

/// The column of a ticket, `None` for a hidden one (`done`, `cancelled`, `aidp:skip`).
pub fn column_of(t: &Ticket) -> Option<Col> {
    let status = t.status.as_str();
    let flow = t.flow_summary.as_ref();
    if status == "cancelled" || has(t, "aidp:skip") {
        return None;
    }
    if status == "done" || has(t, "aidp:done") {
        return None;
    }
    if status == "blocked" || status.starts_with("blocked:") || has(t, "aidp:blocked") {
        return Some(
            if has(t, "aidp:triage") || blocked_reason(t).as_deref() == Some("needs-refine") {
                Col::Triage
            } else {
                Col::Blocked
            },
        );
    }
    if has(t, "aidp:triage") {
        return Some(Col::Triage);
    }
    if flow.is_some_and(|f| matches!(f.status.as_str(), "failed" | "escalated" | "aborted")) {
        return Some(Col::Blocked);
    }
    let step = flow
        .and_then(|f| f.step_id.as_deref())
        .unwrap_or("")
        .to_lowercase();
    let phase = flow
        .and_then(|f| f.phase.as_deref())
        .unwrap_or("")
        .to_lowercase();
    if has(t, "aidp:awaiting-merge")
        || status == "in-review"
        || (flow.is_some_and(|f| f.status == "waiting_human") && step.contains("merge"))
    {
        return Some(Col::Merge);
    }
    let own = t.phase.as_deref();
    if has(t, "aidp:testing") || own == Some("testing") {
        return Some(Col::Test);
    }
    if has(t, "aidp:to-test") || own == Some("to-test") {
        return Some(Col::ToTest);
    }
    if ["test", "unity", "playtest"]
        .iter()
        .any(|k| phase.contains(k))
    {
        return Some(Col::Test);
    }
    if has(t, "aidp:review")
        || has(t, "aidp:fixing")
        || ["review", "revue", "fix"].iter().any(|k| phase.contains(k))
    {
        return Some(Col::Review);
    }
    if has(t, "aidp:in-progress") || status == "in-progress" {
        return Some(Col::Realisation);
    }
    if has(t, "aidp:queued") || status == "queued" {
        return Some(Col::Queued);
    }
    Some(Col::Ready)
}

/// The daemon's `aidp/bug` tag, else its `Bug` type, else the GitHub `bug` label.
pub fn is_bug(t: &Ticket) -> bool {
    t.tags.iter().any(|x| x == "aidp/bug")
        || t.kind
            .as_deref()
            .is_some_and(|k| k.eq_ignore_ascii_case("bug"))
        || t.labels.iter().any(|l| l.eq_ignore_ascii_case("bug"))
}

pub const ROUTES: [(&str, &str); 4] = [
    ("code", "Code"),
    ("art", "Art"),
    ("map", "Map"),
    ("doc", "Doc"),
];

/// The daemon's `route`, else the first matching label, else code.
pub fn route_of(t: &Ticket) -> String {
    if let Some(r) = t.route.as_ref().filter(|r| !r.is_empty()) {
        return r.clone();
    }
    for l in &t.labels {
        let l = l.as_str();
        if matches!(l, "pixelart" | "art" | "sprite")
            || l.starts_with("pixel:")
            || l.starts_with("asset:")
        {
            return "art".into();
        }
        if matches!(l, "map" | "ldtk" | "level" | "salle") {
            return "map".into();
        }
        if matches!(l, "doc" | "bible" | "documentation") {
            return "doc".into();
        }
    }
    "code".into()
}

/// `#n`: the GitHub number, else the trailing digits of the key.
pub fn ticket_number(t: &Ticket) -> String {
    if let Some(n) = t.github_number.filter(|n| *n != 0) {
        return format!("#{n}");
    }
    let start = t
        .key
        .rfind(|c: char| !c.is_ascii_digit())
        .map_or(0, |i| i + 1);
    match &t.key[start..] {
        "" => t.key.clone(),
        d => format!("#{d}"),
    }
}

/// Title without its `feat(art): ` prefix.
pub fn display_title(summary: &str) -> &str {
    const KINDS: [&str; 9] = [
        "feat", "fix", "chore", "docs", "refactor", "test", "style", "perf", "build",
    ];
    let lower = summary.to_ascii_lowercase(); // same byte offsets as `summary`
    for k in KINDS {
        let Some(mut rest) = lower.strip_prefix(k) else {
            continue;
        };
        if let Some(r) = rest.strip_prefix('(') {
            let Some(end) = r.find(')') else { continue };
            rest = &r[end + 1..];
        }
        let rest = rest.strip_prefix('!').unwrap_or(rest);
        if let Some(rest) = rest.strip_prefix(':') {
            let out = summary[summary.len() - rest.len()..].trim_start();
            return if out.is_empty() { summary } else { out };
        }
    }
    summary
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    All,
    Dev,
    Bug,
}

impl Kind {
    pub fn id(self) -> &'static str {
        match self {
            Kind::All => "all",
            Kind::Dev => "dev",
            Kind::Bug => "bug",
        }
    }
    pub fn parse(s: &str) -> Kind {
        match s {
            "dev" => Kind::Dev,
            "bug" => Kind::Bug,
            _ => Kind::All,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Filters {
    /// Empty: all routes.
    pub route: String,
    pub milestone: String,
    pub label: String,
    /// Matched against the title and the `#n`.
    pub query: String,
    pub kind: Kind,
}

impl Filters {
    /// Any filter on (shows « Effacer les filtres »).
    pub fn active(&self) -> bool {
        !self.route.is_empty()
            || !self.milestone.is_empty()
            || !self.label.is_empty()
            || !self.query.trim().is_empty()
            || self.kind != Kind::All
    }
}

pub fn matches_filters(t: &Ticket, f: &Filters, ignore_kind: bool) -> bool {
    if !ignore_kind && f.kind != Kind::All && is_bug(t) != (f.kind == Kind::Bug) {
        return false;
    }
    if !f.route.is_empty() && route_of(t) != f.route {
        return false;
    }
    if !f.milestone.is_empty()
        && t.milestone.as_ref().map_or("", |m| m.title.as_str()) != f.milestone
    {
        return false;
    }
    if !f.label.is_empty() && !t.labels.contains(&f.label) {
        return false;
    }
    let q = f.query.trim().to_lowercase();
    let q = q.strip_prefix('#').unwrap_or(&q);
    q.is_empty()
        || t.summary.to_lowercase().contains(q)
        || ticket_number(t).to_lowercase().contains(q)
}

/// Indices into `tickets`, per column (daemon order kept), filtered.
pub fn build_board(tickets: &[Ticket], f: &Filters) -> [Vec<usize>; 9] {
    let mut board: [Vec<usize>; 9] = Default::default();
    for (i, t) in tickets.iter().enumerate() {
        if let Some(c) = column_of(t) {
            if matches_filters(t, f, false) {
                board[c.index()].push(i);
            }
        }
    }
    board
}

/// What each Tous / Dev / Bugs choice would show, under the other filters: `[all, dev, bug]`.
pub fn kind_counts(tickets: &[Ticket], f: &Filters) -> [usize; 3] {
    let mut c = [0; 3];
    for t in tickets {
        if column_of(t).is_none() || !matches_filters(t, f, true) {
            continue;
        }
        c[0] += 1;
        c[if is_bug(t) { 2 } else { 1 }] += 1;
    }
    c
}

/// Sorted milestones and labels present on the tickets.
pub fn filter_options(tickets: &[Ticket]) -> (Vec<String>, Vec<String>) {
    let mut m = std::collections::BTreeSet::new();
    let mut l = std::collections::BTreeSet::new();
    for t in tickets {
        if let Some(ms) = t.milestone.as_ref().filter(|m| !m.title.is_empty()) {
            m.insert(ms.title.clone());
        }
        l.extend(t.labels.iter().cloned());
    }
    (m.into_iter().collect(), l.into_iter().collect())
}

/// A review that is over: the dev flow ended and the ticket is still in the review column.
pub fn can_send_to_test(t: &Ticket) -> bool {
    column_of(t) == Some(Col::Review)
        && t.flow_summary
            .as_ref()
            .is_some_and(|f| matches!(f.status.as_str(), "done" | "completed"))
}

/// `(daemon target, label, column)`; `None` column: leaves the board.
pub const FORCE_TARGETS: [(&str, &str, Option<Col>); 7] = [
    ("ready", "Prêtes", Some(Col::Ready)),
    ("review", "Revue", Some(Col::Review)),
    ("to-test", "À tester", Some(Col::ToTest)),
    ("testing", "Test Unity", Some(Col::Test)),
    ("merge", "À merger", Some(Col::Merge)),
    ("blocked", "Bloquées", Some(Col::Blocked)),
    ("done", "Faites", None),
];

/// Every forced move but the ticket's own column.
pub fn force_targets_for(t: &Ticket) -> Vec<(&'static str, &'static str)> {
    let col = column_of(t);
    FORCE_TARGETS
        .iter()
        .filter(|(_, _, c)| *c != col)
        .map(|(id, label, _)| (*id, *label))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::types::{FlowSummary, Milestone};

    fn t(status: &str, labels: &[&str]) -> Ticket {
        Ticket {
            key: "GH-1".into(),
            summary: "x".into(),
            status: status.into(),
            labels: labels.iter().map(|s| s.to_string()).collect(),
            ..Default::default()
        }
    }
    fn flow(phase: Option<&str>, status: &str, step: Option<&str>) -> Option<FlowSummary> {
        Some(FlowSummary {
            flow_key: "GH-1".into(),
            status: status.into(),
            phase: phase.map(Into::into),
            step_id: step.map(Into::into),
            iteration: 1,
            started_at: None,
        })
    }

    #[test]
    fn display_title_strips_commit_prefix() {
        for (a, b) in [
            ("feat(art): buste de Garance", "buste de Garance"),
            ("fix(combat): reformer le dash", "reformer le dash"),
            ("chore: nettoyage", "nettoyage"),
            ("Dash en l’air", "Dash en l’air"),
            ("RM-1.A4: cadre", "RM-1.A4: cadre"),
            ("feat(art): ", "feat(art): "),
        ] {
            assert_eq!(display_title(a), b, "{a}");
        }
    }

    #[test]
    fn column_of_table() {
        use Col::*;
        let mut cases: Vec<(Ticket, Option<Col>)> = vec![
            (t("todo", &["aidp:triage"]), Some(Triage)),
            (t("blocked: needs-refine", &[]), Some(Triage)),
            (t("blocked: ci-failed", &[]), Some(Blocked)),
            (t("todo", &["aidp:blocked"]), Some(Blocked)),
            (t("todo", &["aidp:ready"]), Some(Ready)),
            (t("todo", &[]), Some(Ready)),
            (t("queued", &["aidp:queued"]), Some(Queued)),
            (t("in-progress", &["aidp:in-progress"]), Some(Realisation)),
            (t("in-progress", &["aidp:review"]), Some(Review)),
            (t("in-progress", &["aidp:fixing"]), Some(Review)),
            (t("in-progress", &["aidp:testing"]), Some(Test)),
            (t("in-progress", &["aidp:to-test"]), Some(ToTest)),
            (
                t("in-progress", &["aidp:to-test", "aidp:testing"]),
                Some(Test),
            ),
            (
                t("in-progress", &["aidp:to-test", "aidp:review"]),
                Some(ToTest),
            ),
            (t("in-review", &["aidp:awaiting-merge"]), Some(Merge)),
            (t("in-review", &[]), Some(Merge)),
            (t("done", &["aidp:done"]), None),
            (t("done", &[]), None),
            (t("cancelled", &[]), None),
            (t("todo", &["aidp:skip"]), None),
        ];
        let mut p = t("in-progress", &[]);
        p.phase = Some("to-test".into());
        cases.push((p.clone(), Some(ToTest)));
        p.phase = Some("testing".into());
        cases.push((p, Some(Test)));
        for (ticket, col) in cases {
            assert_eq!(column_of(&ticket), col, "{ticket:?}");
        }
    }

    #[test]
    fn live_phase_before_bare_status() {
        let with = |phase, status| {
            let mut x = t("in-progress", &[]);
            x.flow_summary = flow(Some(phase), status, None);
            column_of(&x)
        };
        assert_eq!(with("unity-test", "running"), Some(Col::Test));
        assert_eq!(with("review", "running"), Some(Col::Review));
        assert_eq!(with("implement", "running"), Some(Col::Realisation));
        assert_eq!(with("implement", "escalated"), Some(Col::Blocked));
        let mut m = t("in-progress", &[]);
        m.flow_summary = flow(None, "waiting_human", Some("merge_approval"));
        assert_eq!(column_of(&m), Some(Col::Merge));
    }

    #[test]
    fn route_and_number() {
        let mut x = t("todo", &["pixelart"]);
        x.route = Some("map".into());
        assert_eq!(route_of(&x), "map");
        assert_eq!(route_of(&t("todo", &["bug", "pixel:ui"])), "art");
        assert_eq!(route_of(&t("todo", &["ldtk"])), "map");
        assert_eq!(route_of(&t("todo", &["bible"])), "doc");
        assert_eq!(route_of(&t("todo", &["feature"])), "code");
        let mut n = t("todo", &[]);
        n.github_number = Some(214);
        assert_eq!(ticket_number(&n), "#214");
        n.github_number = None;
        n.key = "GH-37".into();
        assert_eq!(ticket_number(&n), "#37");
        n.key = "ABC".into();
        assert_eq!(ticket_number(&n), "ABC");
    }

    fn keyed(key: &str, mut x: Ticket) -> Ticket {
        x.key = key.into();
        x
    }
    fn keys(tickets: &[Ticket], b: &[Vec<usize>; 9]) -> Vec<String> {
        b.iter()
            .flatten()
            .map(|i| tickets[*i].key.clone())
            .collect()
    }

    #[test]
    fn build_board_filters() {
        let mut a = keyed("GH-1", t("todo", &["aidp:ready", "feature"]));
        a.route = Some("code".into());
        a.milestone = Some(Milestone {
            title: "M1".into(),
            due_on: None,
        });
        let mut b = keyed("GH-2", t("todo", &["aidp:ready"]));
        b.route = Some("art".into());
        b.milestone = Some(Milestone {
            title: "M2".into(),
            due_on: None,
        });
        let ts = vec![
            a,
            b,
            keyed("GH-3", t("done", &[])),
            keyed("GH-4", t("cancelled", &[])),
        ];
        let board = build_board(&ts, &Filters::default());
        assert_eq!(keys(&ts, &board), ["GH-1", "GH-2"]);
        assert_eq!(board[Col::Ready.index()].len(), 2);
        assert!(COLUMNS.iter().all(|(_, l)| *l != "Faites"));
        let f = |g: fn(&mut Filters)| {
            let mut x = Filters::default();
            g(&mut x);
            keys(&ts, &build_board(&ts, &x))
        };
        assert_eq!(f(|x| x.route = "art".into()), ["GH-2"]);
        assert_eq!(f(|x| x.milestone = "M1".into()), ["GH-1"]);
        assert_eq!(f(|x| x.label = "feature".into()), ["GH-1"]);
        assert_eq!(f(|x| x.query = "#2".into()), ["GH-2"]);
    }

    #[test]
    fn kind_filter_and_counts() {
        let mut art = keyed("GH-1", t("todo", &[]));
        art.route = Some("art".into());
        let mut b2 = keyed("GH-2", t("todo", &[]));
        b2.tags = vec!["aidp/bug".into()];
        let b3 = keyed("GH-3", t("in-progress", &["bug", "aidp:in-progress"]));
        let mut b4 = keyed("GH-4", t("done", &[]));
        b4.tags = vec!["aidp/bug".into()];
        let ts = vec![art, b2, b3, b4];
        let kf = |kind| Filters {
            kind,
            ..Default::default()
        };
        assert_eq!(
            keys(&ts, &build_board(&ts, &kf(Kind::Bug))),
            ["GH-2", "GH-3"]
        );
        assert_eq!(keys(&ts, &build_board(&ts, &kf(Kind::Dev))), ["GH-1"]);
        assert_eq!(kind_counts(&ts, &Filters::default()), [3, 1, 2]);
        let f = Filters {
            kind: Kind::Dev,
            route: "art".into(),
            ..Default::default()
        };
        assert_eq!(kind_counts(&ts, &f), [1, 1, 0]);
    }

    #[test]
    fn test_lane_and_send_to_test() {
        let at = |c| COLUMNS.iter().position(|x| x.0 == c).unwrap();
        assert_eq!(at(Col::ToTest), at(Col::Review) + 1);
        assert_eq!(at(Col::Test), at(Col::ToTest) + 1);
        let mut r = t("in-progress", &["aidp:review"]);
        r.flow_summary = flow(Some("review"), "done", None);
        assert!(can_send_to_test(&r));
        r.flow_summary = flow(Some("review"), "running", None);
        assert!(!can_send_to_test(&r));
        let mut s = t("in-progress", &["aidp:to-test"]);
        s.flow_summary = flow(Some("review"), "done", None);
        assert!(!can_send_to_test(&s));
    }

    #[test]
    fn force_targets_skip_own_column() {
        let ids: Vec<_> = force_targets_for(&t("in-progress", &["aidp:to-test"]))
            .iter()
            .map(|x| x.0)
            .collect();
        assert_eq!(
            ids,
            ["ready", "review", "testing", "merge", "blocked", "done"]
        );
    }

    #[test]
    fn bug_detection() {
        let mut a = t("todo", &[]);
        a.tags = vec!["aidp/bug".into()];
        assert!(is_bug(&a));
        let mut b = t("todo", &[]);
        b.kind = Some("Bug".into());
        assert!(is_bug(&b));
        assert!(is_bug(&t("todo", &["bug"])));
        let mut c = t("todo", &["feature"]);
        c.kind = Some("Story".into());
        assert!(!is_bug(&c));
        assert!(!is_bug(&t("todo", &[])));
    }
}
