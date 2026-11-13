//! Board facts of a ticket (ports of `board/columns.ts` and `ticketStatus.ts`): column, route, `#n`.
use super::flow::{flow_icon, IconStatus};
use crate::api::types::Ticket;

pub use crate::tickets::{column_of, route_of, ticket_number, Column, Route, FORCE_TARGETS};

/// Status icon of a ticket from its column and flow summary.
pub fn ticket_icon(t: &Ticket) -> IconStatus {
    let column = column_of(t);
    match column {
        Some(Column::Blocked) => return IconStatus::Failure,
        Some(Column::Merge | Column::Triage) => return IconStatus::Human,
        _ => {}
    }
    let flow = t
        .flow_summary
        .as_ref()
        .map_or(IconStatus::Pending, |f| flow_icon(&f.status));
    if flow != IconStatus::Pending {
        return flow;
    }
    if matches!(
        column,
        Some(Column::Realisation | Column::Review | Column::Test)
    ) {
        IconStatus::Running
    } else {
        IconStatus::Pending
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(status: &str) -> Ticket {
        Ticket {
            key: "GH-214".into(),
            status: status.into(),
            ..Default::default()
        }
    }

    #[test]
    fn icon_from_column_and_flow() {
        assert_eq!(ticket_icon(&t("in-review")), IconStatus::Human);
        assert_eq!(ticket_icon(&t("in-progress")), IconStatus::Running);
        assert_eq!(ticket_icon(&t("todo")), IconStatus::Pending);
    }
}
