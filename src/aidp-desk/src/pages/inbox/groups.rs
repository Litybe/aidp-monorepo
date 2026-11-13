//! Port of `pages/inbox/groups.ts`: everything waiting for a human, in the groups of the page.
use crate::api::types::{InboxEntry, Ticket};
use crate::pages::home::columns::is_blocked_status;
use crate::ui::Tone;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroupId {
    Merges,
    Questions,
    Budget,
    Decisions,
    Blocked,
    Others,
}

pub struct GroupDef {
    pub id: GroupId,
    pub title: &'static str,
    pub tone: Tone,
}

/// Most urgent first; Home shows the first rows in this order.
pub const GROUPS: [GroupDef; 6] = [
    GroupDef {
        id: GroupId::Merges,
        title: "Merges à valider",
        tone: Tone::Accent,
    },
    GroupDef {
        id: GroupId::Questions,
        title: "Questions de session",
        tone: Tone::Warn,
    },
    GroupDef {
        id: GroupId::Budget,
        title: "Dépassements de budget",
        tone: Tone::Danger,
    },
    GroupDef {
        id: GroupId::Decisions,
        title: "Décisions de flow",
        tone: Tone::Human,
    },
    GroupDef {
        id: GroupId::Blocked,
        title: "Issues bloquées",
        tone: Tone::Warn,
    },
    GroupDef {
        id: GroupId::Others,
        title: "À consulter",
        tone: Tone::Muted,
    },
];

/// A `flow.human` entry, parsed: `detail` reads `<ticket key> / <step id>`.
pub struct FlowDecision<'a> {
    pub entry: &'a InboxEntry,
    pub key: String,
    pub step_id: String,
}

impl FlowDecision<'_> {
    /// Stable row id: the inbox item id, else `key/step`.
    pub fn id(&self) -> String {
        self.entry
            .fingerprint
            .clone()
            .unwrap_or_else(|| format!("{}/{}", self.key, self.step_id))
    }
}

/// Splits on `\s+/\s+` and keeps the first two parts.
pub fn parse_flow_decision(entry: &InboxEntry) -> Option<FlowDecision<'_>> {
    if entry.kind != "flow.human" {
        return None;
    }
    let d = entry.detail.as_deref()?;
    let b = d.as_bytes();
    let mut parts = Vec::new();
    let mut from = 0;
    for (i, _) in d.match_indices('/') {
        let ws = |c: Option<&u8>| c.is_some_and(u8::is_ascii_whitespace);
        if i > 0 && ws(b.get(i - 1)) && ws(b.get(i + 1)) {
            parts.push(&d[from..i]);
            from = i + 1;
        }
    }
    parts.push(&d[from..]);
    let (key, step) = (parts.first()?.trim(), parts.get(1)?.trim());
    if key.is_empty() || step.is_empty() || parts.len() < 2 {
        return None;
    }
    Some(FlowDecision {
        entry,
        key: key.into(),
        step_id: step.into(),
    })
}

#[derive(Default)]
pub struct InboxGroups<'a> {
    pub merges: Vec<FlowDecision<'a>>,
    pub budget: Vec<FlowDecision<'a>>,
    pub decisions: Vec<FlowDecision<'a>>,
    pub questions: Vec<&'a InboxEntry>,
    pub others: Vec<&'a InboxEntry>,
    pub blocked: Vec<&'a Ticket>,
}

impl InboxGroups<'_> {
    pub fn len_of(&self, id: GroupId) -> usize {
        match id {
            GroupId::Merges => self.merges.len(),
            GroupId::Questions => self.questions.len(),
            GroupId::Budget => self.budget.len(),
            GroupId::Decisions => self.decisions.len(),
            GroupId::Blocked => self.blocked.len(),
            GroupId::Others => self.others.len(),
        }
    }
    pub fn total(&self) -> usize {
        GROUPS.iter().map(|g| self.len_of(g.id)).sum()
    }
}

/// A running session without question is not a decision; a blocked issue is.
pub fn needs_decision(e: &InboxEntry) -> bool {
    e.kind != "runningSession"
}

pub fn group_inbox<'a>(entries: &'a [InboxEntry], tickets: &'a [Ticket]) -> InboxGroups<'a> {
    let mut g = InboxGroups::default();
    for e in entries.iter().filter(|e| needs_decision(e)) {
        if let Some(d) = parse_flow_decision(e) {
            let step = d.step_id.to_lowercase();
            if step.contains("merge") {
                g.merges.push(d);
            } else if step.contains("budget") {
                g.budget.push(d);
            } else {
                g.decisions.push(d);
            }
        } else if e.kind == "gate" {
            g.questions.push(e);
        } else {
            g.others.push(e);
        }
    }
    g.blocked = tickets
        .iter()
        .filter(|t| is_blocked_status(&t.status))
        .collect();
    g
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::home::columns::tests::ticket;

    fn entry(kind: &str, detail: Option<&str>) -> InboxEntry {
        InboxEntry {
            kind: kind.into(),
            title: "t".into(),
            detail: detail.map(Into::into),
            ..Default::default()
        }
    }

    #[test]
    fn splits_merges_budget_questions_blocked_and_skips_running() {
        let entries = vec![
            entry("flow.human", Some("GH-12 / merge_gate")),
            entry("flow.human", Some("GH-13 / budget_gate")),
            entry("flow.human", Some("GH-15 / approve")),
            entry("gate", None),
            entry("runningSession", None),
            entry("failure", Some("boom")),
        ];
        let tickets = vec![
            ticket("GH-14", "blocked: ci-failed", &[]),
            ticket("GH-1", "todo", &[]),
        ];
        let g = group_inbox(&entries, &tickets);
        assert_eq!(
            g.merges.iter().map(|d| d.key.as_str()).collect::<Vec<_>>(),
            ["GH-12"]
        );
        assert_eq!(g.merges[0].step_id, "merge_gate");
        assert_eq!(g.budget[0].key, "GH-13");
        assert_eq!(g.decisions[0].key, "GH-15");
        assert_eq!(g.questions.len(), 1);
        assert_eq!(g.others.len(), 1);
        assert_eq!(g.blocked[0].key, "GH-14");
        assert_eq!(g.total(), 6);
    }

    #[test]
    fn refuses_a_malformed_flow_human_detail() {
        assert!(parse_flow_decision(&entry("flow.human", Some("n'importe quoi"))).is_none());
        assert!(parse_flow_decision(&entry("flow.human", Some("a/b"))).is_none());
        assert!(parse_flow_decision(&entry("flow.human", None)).is_none());
        assert!(parse_flow_decision(&entry("gate", Some("a / b"))).is_none());
        let e = entry("flow.human", Some("A /  B / c"));
        let d = parse_flow_decision(&e).unwrap();
        assert_eq!((d.key.as_str(), d.step_id.as_str()), ("A", "B"));
    }
}
