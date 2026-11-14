//! Port of `pages/unity/testQueue.ts` and `TestQueueCard.tsx` (C13 test lane).
use crate::api::keys;
use crate::api::types::{List, QueueEntry, Ticket};
use crate::cx::Cx;
use crate::pages::home::columns::{column_of, ticket_number, Column};
use crate::pages::inbox::items::seg;
use crate::ui;
use egui::RichText;
use serde_json::json;

pub struct TestQueue<'a> {
    /// The issue under test in the main checkout (one at a time).
    pub current: Option<&'a Ticket>,
    /// The `to-test` issues in the daemon's order.
    pub waiting: Vec<&'a Ticket>,
}

pub fn test_queue(tickets: &[Ticket]) -> TestQueue<'_> {
    let mut q = TestQueue {
        current: None,
        waiting: vec![],
    };
    for t in tickets {
        match column_of(t) {
            Some(Column::Test) => {
                q.current.get_or_insert(t);
            }
            Some(Column::ToTest) => q.waiting.push(t),
            _ => {}
        }
    }
    q
}

/// « File de test »; draws nothing without tickets or without anything to test.
pub fn card(ui: &mut egui::Ui, cx: &mut Cx) {
    let tickets = cx.get::<List<Ticket>>(keys::TICKET_LIST, "/tickets");
    let queue = cx.get::<List<QueueEntry>>(keys::QUEUE_LIST, "/queue");
    let Some(tickets) = tickets.data.as_deref() else {
        return;
    };
    let q = test_queue(&tickets.0);
    if q.current.is_none() && q.waiting.is_empty() {
        return;
    }
    let faint = crate::theme::get().ink_faint;
    ui::card(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new("File de test").family(crate::theme::bold_family()));
        if let Some(c) = q.current {
            ui.horizontal_wrapped(|ui| {
                ui::muted(ui, "En cours");
                ui.label(RichText::new(ticket_number(c)).monospace().small());
                ui.label(&c.summary);
                if let Some(b) = &c.branch {
                    ui.label(RichText::new(b).monospace().small().color(faint));
                }
                let step = c
                    .flow_summary
                    .as_ref()
                    .and_then(|f| f.step_id.as_ref().or(f.phase.as_ref()));
                if let Some(s) = step {
                    ui.label(RichText::new(format!("étape {s}")).small());
                }
            });
        } else {
            ui::muted(ui, "Aucune issue en test.");
        }
        for (i, t) in q.waiting.iter().enumerate() {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(format!("{}.", i + 1)).small().color(faint));
                ui.label(RichText::new(ticket_number(t)).monospace().small());
                ui.label(&t.summary);
                if let Some(b) = &t.branch {
                    ui.label(RichText::new(b).monospace().small().color(faint));
                }
                if i > 0 {
                    let entry = queue
                        .data
                        .as_deref()
                        .and_then(|l| l.0.iter().find(|e| e.target.as_deref() == Some(&t.key)));
                    let (path, body) = match entry {
                        Some(e) => (format!("/queue/{}/promote", seg(&e.id)), None),
                        None => (format!("/tickets/{}/start", seg(&t.key)), Some(json!({}))),
                    };
                    let id = format!("promote:{}", t.key);
                    cx.action_button(ui, &id, "Monter en priorité", &path, body, None);
                    ui::settle::on_done(cx, &id, &[keys::QUEUE_LIST, keys::TICKET_LIST]);
                }
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::home::columns::tests::ticket;

    #[test]
    fn current_then_waiting_in_daemon_order() {
        let t = vec![
            ticket("GH-1", "todo", &["aidp:to-test"]),
            ticket("GH-2", "todo", &["aidp:testing"]),
            ticket("GH-3", "todo", &["aidp:testing"]),
            ticket("GH-4", "todo", &["aidp:to-test"]),
            ticket("GH-5", "todo", &[]),
        ];
        let q = test_queue(&t);
        assert_eq!(q.current.map(|t| t.key.as_str()), Some("GH-2"));
        assert_eq!(
            q.waiting.iter().map(|t| t.key.as_str()).collect::<Vec<_>>(),
            ["GH-1", "GH-4"]
        );
        let q = test_queue(&[]);
        assert!(q.current.is_none() && q.waiting.is_empty());
    }
}
