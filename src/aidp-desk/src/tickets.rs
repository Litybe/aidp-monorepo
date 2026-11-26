//! Board facts of a ticket shared by every page (port of `board/columns.ts`): column, route, `#n`.
use crate::api::types::Ticket;
use crate::ui::Tone;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Column {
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
pub const COLUMNS: [Column; 9] = [
    Column::Triage,
    Column::Ready,
    Column::Queued,
    Column::Realisation,
    Column::Review,
    Column::ToTest,
    Column::Test,
    Column::Merge,
    Column::Blocked,
];

impl Column {
    pub fn index(self) -> usize {
        COLUMNS.iter().position(|c| *c == self).unwrap_or(0)
    }
    pub fn label(self) -> &'static str {
        match self {
            Column::Triage => "Triage",
            Column::Ready => "Prêtes",
            Column::Queued => "En file",
            Column::Realisation => "Réalisation",
            Column::Review => "Revue",
            Column::ToTest => "À tester",
            Column::Test => "Test Unity",
            Column::Merge => "À merger",
            Column::Blocked => "Bloquées",
        }
    }
    /// Colour family: waiting (accent), working, testing (warn), merge (ok), stuck (danger).
    pub fn tone(self) -> Tone {
        match self {
            Column::Triage => Tone::Muted,
            Column::Ready | Column::Queued => Tone::Accent,
            Column::Realisation | Column::Review => Tone::Human, // violet family
            Column::ToTest | Column::Test => Tone::Warn,
            Column::Merge => Tone::Ok,
            Column::Blocked => Tone::Danger,
        }
    }
}

fn has(t: &Ticket, label: &str) -> bool {
    t.labels.iter().any(|l| l == label)
}

fn mentions(text: &str, words: &[&str]) -> bool {
    let t = text.to_lowercase();
    words.iter().any(|w| t.contains(w))
}

pub fn blocked_reason(t: &Ticket) -> Option<String> {
    if let Some(r) = t
        .blocked_reason_snake
        .as_ref()
        .or(t.blocked_reason.as_ref())
        .or(t.autopilot.as_ref().and_then(|a| a.blocked_reason.as_ref()))
        .filter(|r| !r.is_empty())
    {
        return Some(r.clone());
    }
    // JS `status.split(/:\s*/, 2)[1]`: the text between the first and the second colon.
    let (_, rest) = t.status.split_once(':')?;
    let reason = rest.trim_start().split(':').next().unwrap_or("");
    (!reason.is_empty()).then(|| reason.to_string())
}

/// The column of a ticket, `None` for a ticket the board hides (`done`, `cancelled`, `aidp:skip`).
/// Order matters: end states, waiting-for-human states, live flow phase, labels, bare status.
pub fn column_of(t: &Ticket) -> Option<Column> {
    let status = t.status.as_str();
    let flow = t.flow_summary.as_ref();
    if status == "cancelled" || has(t, "aidp:skip") || status == "done" || has(t, "aidp:done") {
        return None;
    }
    if status == "blocked" || status.starts_with("blocked:") || has(t, "aidp:blocked") {
        return Some(
            if has(t, "aidp:triage") || blocked_reason(t).as_deref() == Some("needs-refine") {
                Column::Triage
            } else {
                Column::Blocked
            },
        );
    }
    if has(t, "aidp:triage") {
        return Some(Column::Triage);
    }
    if flow.is_some_and(|f| matches!(f.status.as_str(), "failed" | "escalated" | "aborted")) {
        return Some(Column::Blocked);
    }
    let step = flow.and_then(|f| f.step_id.as_deref()).unwrap_or("");
    let phase = flow.and_then(|f| f.phase.as_deref()).unwrap_or("");
    let tphase = t.phase.as_deref();
    if has(t, "aidp:awaiting-merge")
        || status == "in-review"
        || (flow.is_some_and(|f| f.status == "waiting_human") && mentions(step, &["merge"]))
    {
        return Some(Column::Merge);
    }
    if has(t, "aidp:testing") || tphase == Some("testing") {
        return Some(Column::Test);
    }
    if has(t, "aidp:to-test") || tphase == Some("to-test") {
        return Some(Column::ToTest);
    }
    if mentions(phase, &["test", "unity", "playtest"]) {
        return Some(Column::Test);
    }
    if has(t, "aidp:review")
        || has(t, "aidp:fixing")
        || mentions(phase, &["review", "revue", "fix"])
    {
        return Some(Column::Review);
    }
    if has(t, "aidp:in-progress") || status == "in-progress" {
        return Some(Column::Realisation);
    }
    if has(t, "aidp:queued") || status == "queued" {
        return Some(Column::Queued);
    }
    Some(Column::Ready)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    Code,
    Art,
    Map,
    Doc,
    Audio,
}

impl Route {
    pub fn id(self) -> &'static str {
        match self {
            Route::Code => "code",
            Route::Art => "art",
            Route::Map => "map",
            Route::Doc => "doc",
            Route::Audio => "audio",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Route::Code => "Code",
            Route::Art => "Art",
            Route::Map => "Map",
            Route::Doc => "Doc",
            Route::Audio => "Audio",
        }
    }
    pub fn glyph(self) -> &'static str {
        match self {
            Route::Code => "</>",
            Route::Art => "Art",
            Route::Map => "Map",
            Route::Doc => "Doc",
            Route::Audio => "Audio",
        }
    }
    pub fn visual(self) -> bool {
        matches!(self, Route::Art | Route::Map)
    }
}

/// The route of a ticket: the daemon's `route`, else the first matching label, else code.
pub fn route_of(t: &Ticket) -> Route {
    match t.route.as_deref() {
        Some("code") => return Route::Code,
        Some("art") => return Route::Art,
        Some("map") => return Route::Map,
        Some("doc") => return Route::Doc,
        Some("audio") => return Route::Audio,
        _ => {}
    }
    for l in &t.labels {
        if matches!(l.as_str(), "pixelart" | "art" | "sprite")
            || l.starts_with("pixel:")
            || l.starts_with("asset:")
        {
            return Route::Art;
        }
        if matches!(l.as_str(), "map" | "ldtk" | "level" | "salle") {
            return Route::Map;
        }
        if matches!(l.as_str(), "doc" | "bible" | "documentation") {
            return Route::Doc;
        }
        if matches!(l.as_str(), "audio" | "sfx" | "music") {
            return Route::Audio;
        }
    }
    Route::Code
}

/// `#n`: the GitHub number, else the trailing digits of the key (`GH-214`).
pub fn ticket_number(t: &Ticket) -> String {
    if let Some(n) = t.github_number.filter(|n| *n > 0) {
        return format!("#{n}");
    }
    let digits: String = t
        .key
        .chars()
        .rev()
        .take_while(char::is_ascii_digit)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    if digits.is_empty() {
        t.key.clone()
    } else {
        format!("#{digits}")
    }
}

/// `(daemon target, label, column)`; `None` column: leaves the board.
pub const FORCE_TARGETS: [(&str, &str, Option<Column>); 7] = [
    ("ready", "Prêtes", Some(Column::Ready)),
    ("review", "Revue", Some(Column::Review)),
    ("to-test", "À tester", Some(Column::ToTest)),
    ("testing", "Test Unity", Some(Column::Test)),
    ("merge", "À merger", Some(Column::Merge)),
    ("blocked", "Bloquées", Some(Column::Blocked)),
    ("done", "Faites", None),
];

/// Flow statuses that count as "active".
pub fn is_active_flow(status: &str) -> bool {
    matches!(
        status,
        "running" | "pausing" | "waiting_human" | "waiting_external"
    )
}

/// `blocked` or `blocked: <reason>`.
pub fn is_blocked_status(status: &str) -> bool {
    status == "blocked" || status.starts_with("blocked:")
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::api::types::FlowSummary;

    pub fn ticket(key: &str, status: &str, labels: &[&str]) -> Ticket {
        Ticket {
            key: key.into(),
            summary: key.into(),
            status: status.into(),
            labels: labels.iter().map(|s| s.to_string()).collect(),
            ..Default::default()
        }
    }

    fn t(status: &str) -> Ticket {
        ticket("GH-214", status, &[])
    }

    #[test]
    fn columns_follow_the_priority_order() {
        assert_eq!(column_of(&t("done")), None);
        assert_eq!(column_of(&t("todo")), Some(Column::Ready));
        assert_eq!(column_of(&t("in-progress")), Some(Column::Realisation));
        assert_eq!(column_of(&t("in-review")), Some(Column::Merge));
        assert_eq!(column_of(&t("blocked: needs-refine")), Some(Column::Triage));
        assert_eq!(column_of(&t("blocked: ci")), Some(Column::Blocked));
        let mut x = t("in-progress");
        x.phase = Some("to-test".into());
        assert_eq!(column_of(&x), Some(Column::ToTest));
        x.flow_summary = Some(FlowSummary {
            status: "escalated".into(),
            ..Default::default()
        });
        assert_eq!(column_of(&x), Some(Column::Blocked));
        let mut y = t("todo");
        y.labels = vec!["aidp:skip".into()];
        assert_eq!(column_of(&y), None);
    }

    #[test]
    fn route_and_number() {
        let mut x = t("todo");
        assert_eq!(route_of(&x), Route::Code);
        x.labels = vec!["pixel:sprite".into()];
        assert_eq!(route_of(&x), Route::Art);
        x.route = Some("map".into());
        assert_eq!(route_of(&x), Route::Map);
        assert_eq!(ticket_number(&x), "#214");
        x.github_number = Some(9);
        assert_eq!(ticket_number(&x), "#9");
        x.github_number = None;
        x.key = "abc".into();
        assert_eq!(ticket_number(&x), "abc");
        assert_eq!(
            blocked_reason(&t("blocked: ci: red")).as_deref(),
            Some("ci")
        );
    }
}
