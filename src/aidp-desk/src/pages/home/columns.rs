//! Board columns of a ticket (port of `aidp-studio/src/pages/board/columns.ts`, the parts Home, Inbox and Unity read).

pub use crate::tickets::{
    blocked_reason, column_of, is_active_flow, is_blocked_status, ticket_number, Column, COLUMNS,
};

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::api::types::{FlowSummary, Ticket};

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
        assert_eq!(
            crate::tickets::route_of(&ticket("a", "todo", &["pixel:16"])).id(),
            "art"
        );
        assert_eq!(
            crate::tickets::route_of(&ticket("a", "todo", &["ldtk"])).id(),
            "map"
        );
        assert_eq!(
            crate::tickets::route_of(&ticket("a", "todo", &[])).id(),
            "code"
        );
    }
}
