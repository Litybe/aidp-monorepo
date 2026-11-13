//! Port of `pages/home/summary.ts`: what the tiles and the pipeline bar show.
use super::columns::{column_of, is_active_flow, Column, COLUMNS};
use crate::api::types::Ticket;

pub struct Summary {
    /// Indices (in the ticket list) of tickets whose flow is running or waiting.
    pub active: Vec<usize>,
    /// Flows waiting for a human right now.
    pub waiting: usize,
    pub counts: [usize; 9],
    pub total: usize,
}

impl Summary {
    pub fn count(&self, c: Column) -> usize {
        self.counts[c.index()]
    }
}

pub fn summarize(tickets: &[Ticket]) -> Summary {
    let mut counts = [0; 9];
    let mut active = Vec::new();
    for (i, t) in tickets.iter().enumerate() {
        if let Some(c) = column_of(t) {
            counts[c.index()] += 1;
        }
        if t.flow_summary
            .as_ref()
            .is_some_and(|f| is_active_flow(&f.status))
        {
            active.push(i);
        }
    }
    let waiting = active
        .iter()
        .filter(|&&i| {
            tickets[i]
                .flow_summary
                .as_ref()
                .is_some_and(|f| f.status == "waiting_human")
        })
        .count();
    Summary {
        active,
        waiting,
        total: counts.iter().sum(),
        counts,
    }
}

pub struct Segment {
    pub column: Column,
    pub label: &'static str,
    pub count: usize,
    pub percent: f64,
}

/// Non-empty columns, width in percent of the visible tickets.
pub fn pipeline_segments(s: &Summary) -> Vec<Segment> {
    if s.total == 0 {
        return vec![];
    }
    COLUMNS
        .iter()
        .filter(|c| s.count(**c) > 0)
        .map(|&column| Segment {
            column,
            label: column.label(),
            count: s.count(column),
            percent: s.count(column) as f64 / s.total as f64 * 100.0,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::columns::tests::ticket;
    use super::*;
    use crate::api::types::FlowSummary;

    fn flowing(key: &str, status: &str, step: &str) -> Ticket {
        let mut t = ticket(key, "in-progress", &[]);
        t.flow_summary = Some(FlowSummary {
            flow_key: key.into(),
            status: status.into(),
            step_id: Some(step.into()),
            ..Default::default()
        });
        t
    }

    fn sample() -> Vec<Ticket> {
        vec![
            ticket("GH-11", "todo", &[]),
            flowing("GH-13", "running", "implement"),
            flowing("GH-14", "waiting_human", "approve"),
            ticket("GH-15", "blocked: ci-failed", &[]),
            ticket("GH-16", "done", &[]),
        ]
    }

    #[test]
    fn counts_active_waiting_and_columns() {
        let s = summarize(&sample());
        assert_eq!(s.active, vec![1, 2]);
        assert_eq!(s.waiting, 1);
        assert_eq!(s.count(Column::Ready), 1);
        assert_eq!(s.count(Column::Realisation), 2);
        assert_eq!(s.count(Column::Blocked), 1);
        assert_eq!(s.total, 4);
    }

    #[test]
    fn pipeline_spreads_over_non_empty_columns() {
        let t = vec![ticket("a", "todo", &[]), ticket("b", "blocked: x", &[])];
        let seg = pipeline_segments(&summarize(&t));
        assert_eq!(
            seg.iter().map(|s| s.column).collect::<Vec<_>>(),
            vec![Column::Ready, Column::Blocked]
        );
        assert_eq!(seg[0].percent, 50.0);
        assert!(pipeline_segments(&summarize(&[])).is_empty());
    }
}
