//! Board columns of a ticket (port of `aidp-studio/src/pages/board/columns.ts`, the parts Home, Inbox and Unity read).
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

/// Left to right, with their labels.
pub const COLUMNS: [(Column, &str); 9] = [
    (Column::Triage, "Triage"),
    (Column::Ready, "Prêtes"),
    (Column::Queued, "En file"),
    (Column::Realisation, "Réalisation"),
    (Column::Review, "Revue"),
    (Column::ToTest, "À tester"),
    (Column::Test, "Test Unity"),
    (Column::Merge, "À merger"),
    (Column::Blocked, "Bloquées"),
];

impl Column {
    pub fn index(self) -> usize {
        COLUMNS.iter().position(|c| c.0 == self).unwrap_or(0)
    }
    pub fn tone(self) -> Tone {
        match self {
            Column::Triage => Tone::Muted,
            Column::Ready | Column::Queued => Tone::Accent,
            Column::Realisation | Column::Review => Tone::Human,
            Column::ToTest | Column::Test => Tone::Warn,
            Column::Merge => Tone::Ok,
            Column::Blocked => Tone::Danger,
        }
    }
}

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

pub fn blocked_reason(t: &Ticket) -> Option<String> {
    if let Some(r) = t
        .blocked_reason
        .as_deref()
        .or(t.blocked_reason_snake.as_deref())
        .filter(|r| !r.is_empty())
    {
        return Some(r.to_string());
    }
    let (_, reason) = t.status.split_once(':')?;
    let reason = reason.trim_start();
    (!reason.is_empty()).then(|| reason.to_string())
}

/// The column of a ticket, `None` for a ticket the board hides (`done`, `cancelled`, `aidp:skip`).
pub fn column_of(t: &Ticket) -> Option<Column> {
    let has = |l: &str| t.labels.iter().any(|x| x == l);
    let status = t.status.as_str();
    let flow = t.flow_summary.as_ref();
    if status == "cancelled" || has("aidp:skip") || status == "done" || has("aidp:done") {
        return None;
    }
    if is_blocked_status(status) || has("aidp:blocked") {
        return Some(
            if has("aidp:triage") || blocked_reason(t).as_deref() == Some("needs-refine") {
                Column::Triage
            } else {
                Column::Blocked
            },
        );
    }
    if has("aidp:triage") {
        return Some(Column::Triage);
    }
    if flow.is_some_and(|f| matches!(f.status.as_str(), "failed" | "escalated" | "aborted")) {
        return Some(Column::Blocked);
    }
    let step = flow
        .and_then(|f| f.step_id.as_deref())
        .unwrap_or("")
        .to_lowercase();
    let phase = flow
        .and_then(|f| f.phase.as_deref())
        .unwrap_or("")
        .to_lowercase();
    if has("aidp:awaiting-merge")
        || status == "in-review"
        || (flow.is_some_and(|f| f.status == "waiting_human") && step.contains("merge"))
    {
        return Some(Column::Merge);
    }
    let tphase = t.phase.as_deref();
    if has("aidp:testing") || tphase == Some("testing") {
        return Some(Column::Test);
    }
    if has("aidp:to-test") || tphase == Some("to-test") {
        return Some(Column::ToTest);
    }
    if ["test", "unity", "playtest"]
        .iter()
        .any(|k| phase.contains(k))
    {
        return Some(Column::Test);
    }
    if has("aidp:review")
        || has("aidp:fixing")
        || ["review", "revue", "fix"].iter().any(|k| phase.contains(k))
    {
        return Some(Column::Review);
    }
    if has("aidp:in-progress") || status == "in-progress" {
        return Some(Column::Realisation);
    }
    if has("aidp:queued") || status == "queued" {
        return Some(Column::Queued);
    }
    Some(Column::Ready)
}

/// `code` | `art` | `map` | `doc`: the daemon's route, else the first matching label, else code.
pub fn route_of(t: &Ticket) -> &str {
    if let Some(r) = t.route.as_deref().filter(|r| !r.is_empty()) {
        return r;
    }
    for l in &t.labels {
        let l = l.as_str();
        if matches!(l, "pixelart" | "art" | "sprite")
            || l.starts_with("pixel:")
            || l.starts_with("asset:")
        {
            return "art";
        }
        if matches!(l, "map" | "ldtk" | "level" | "salle") {
            return "map";
        }
        if matches!(l, "doc" | "bible" | "documentation") {
            return "doc";
        }
    }
    "code"
}

pub fn route_icon(route: &str) -> &'static str {
    match route {
        "art" => "◐ Art",
        "map" => "▦ Map",
        "doc" => "≡ Doc",
        _ => "</> Code",
    }
}

/// `#n`: the GitHub number, else the trailing digits of the key, else the key.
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

    #[test]
    fn columns_by_state() {
        assert_eq!(column_of(&ticket("a", "todo", &[])), Some(Column::Ready));
        assert_eq!(column_of(&ticket("a", "queued", &[])), Some(Column::Queued));
        assert_eq!(
            column_of(&ticket("a", "in-progress", &[])),
            Some(Column::Realisation)
        );
        assert_eq!(
            column_of(&ticket("a", "in-review", &[])),
            Some(Column::Merge)
        );
        assert_eq!(column_of(&ticket("a", "done", &[])), None);
        assert_eq!(column_of(&ticket("a", "todo", &["aidp:skip"])), None);
        assert_eq!(
            column_of(&ticket("a", "blocked: ci-failed", &[])),
            Some(Column::Blocked)
        );
        assert_eq!(
            column_of(&ticket("a", "blocked: needs-refine", &[])),
            Some(Column::Triage)
        );
        assert_eq!(
            column_of(&ticket("a", "todo", &["aidp:to-test"])),
            Some(Column::ToTest)
        );
        let mut t = ticket("a", "todo", &[]);
        t.flow_summary = Some(FlowSummary {
            status: "waiting_human".into(),
            step_id: Some("Merge_Gate".into()),
            ..Default::default()
        });
        assert_eq!(column_of(&t), Some(Column::Merge));
        t.flow_summary = Some(FlowSummary {
            status: "running".into(),
            phase: Some("Playtest".into()),
            ..Default::default()
        });
        assert_eq!(column_of(&t), Some(Column::Test));
    }

    #[test]
    fn reason_number_route() {
        assert_eq!(
            blocked_reason(&ticket("a", "blocked: ci-failed", &[])).as_deref(),
            Some("ci-failed")
        );
        assert_eq!(blocked_reason(&ticket("a", "blocked", &[])), None);
        assert_eq!(ticket_number(&ticket("GH-214", "todo", &[])), "#214");
        assert_eq!(ticket_number(&ticket("abc", "todo", &[])), "abc");
        assert_eq!(route_of(&ticket("a", "todo", &["pixel:16"])), "art");
        assert_eq!(route_of(&ticket("a", "todo", &["ldtk"])), "map");
        assert_eq!(route_of(&ticket("a", "todo", &[])), "code");
    }
}
