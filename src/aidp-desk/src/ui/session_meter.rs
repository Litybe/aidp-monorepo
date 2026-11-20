//! Per-session context gauge and agent task list, shared by the Activité tab and the Agents page.
use super::Tone;
use crate::api::types::{AgentTask, ContextUsage};
use crate::theme;
use egui::{vec2, Rect, RichText, Sense, Ui};

/// From this share of the window the context gauge turns to the warning colour.
pub const CONTEXT_WARN_PERCENT: f64 = 80.0;
const GAUGE_W: f32 = 72.0;
const IN_PROGRESS: &str = "in_progress";
const COMPLETED: &str = "completed";

/// `(done, total, label of the item in progress)`.
pub fn task_progress(tasks: &[AgentTask]) -> (usize, usize, Option<&str>) {
    let done = tasks.iter().filter(|t| t.status == COMPLETED).count();
    let current = tasks
        .iter()
        .find(|t| t.status == IN_PROGRESS)
        .map(|t| t.subject.as_str());
    (done, tasks.len(), current)
}

/// `3/7 · item en cours`; `None` when the agent keeps no list.
pub fn task_summary(tasks: &[AgentTask]) -> Option<String> {
    let (done, total, current) = task_progress(tasks);
    (total > 0).then(|| match current {
        Some(item) => format!("{done}/{total} · {item}"),
        None => format!("{done}/{total}"),
    })
}

pub fn context_tone(c: &ContextUsage) -> Tone {
    if c.percent >= CONTEXT_WARN_PERCENT {
        Tone::Warn
    } else {
        Tone::Muted
    }
}

/// Thin bar + `NN % contexte`.
pub fn context_gauge(ui: &mut Ui, c: &ContextUsage) {
    let t = theme::get();
    let tone = context_tone(c);
    let color = if tone == Tone::Warn {
        tone.color()
    } else {
        t.ink_muted
    };
    let resp = ui
        .horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let (rect, _) = ui.allocate_exact_size(vec2(GAUGE_W, 4.0), Sense::hover());
            let p = ui.painter();
            p.rect_filled(rect, 2.0, t.raised);
            let w = rect.width() * (c.percent / 100.0).clamp(0.0, 1.0) as f32;
            p.rect_filled(Rect::from_min_size(rect.min, vec2(w, 4.0)), 2.0, color);
            ui.label(
                RichText::new(format!("{} % contexte", c.percent.round()))
                    .small()
                    .color(color),
            );
        })
        .response;
    let mut tip = format!(
        "{} / {} jetons",
        crate::format::tokens(c.tokens),
        crate::format::tokens(c.window)
    );
    if c.compactions > 0 {
        tip.push_str(&format!("\n{} compactage(s)", c.compactions));
    }
    resp.on_hover_text(tip);
}

/// Checklist, the item in progress highlighted, `done/total` first.
pub fn task_checklist(ui: &mut Ui, tasks: &[AgentTask]) {
    let t = theme::get();
    let (done, total, _) = task_progress(tasks);
    if total == 0 {
        return;
    }
    ui.label(
        RichText::new(format!("Tâches {done}/{total}"))
            .small()
            .color(t.ink_muted),
    );
    for task in tasks {
        let (mark, color) = match task.status.as_str() {
            COMPLETED => ("☑", t.ink_faint),
            IN_PROGRESS => ("▶", t.running),
            _ => ("☐", t.ink_muted),
        };
        let mut text = RichText::new(format!("{mark} {}", task.subject))
            .small()
            .color(color);
        if task.status == IN_PROGRESS {
            text = text.strong();
        }
        ui.label(text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn task(status: &str, subject: &str) -> AgentTask {
        AgentTask {
            id: "1".into(),
            subject: subject.into(),
            status: status.into(),
        }
    }

    #[test]
    fn summary_counts_done_and_names_the_current_item() {
        let tasks = [
            task("completed", "a"),
            task("in_progress", "écrire"),
            task("pending", "c"),
        ];
        assert_eq!(task_summary(&tasks).as_deref(), Some("1/3 · écrire"));
        assert_eq!(
            task_summary(&[task("completed", "a")]).as_deref(),
            Some("1/1")
        );
        assert_eq!(task_summary(&[]), None);
    }

    #[test]
    fn context_warns_from_eighty_percent() {
        let at = |percent| ContextUsage {
            percent,
            ..Default::default()
        };
        assert_eq!(context_tone(&at(79.9)), Tone::Muted);
        assert_eq!(context_tone(&at(80.0)), Tone::Warn);
    }

    #[test]
    fn row_without_the_new_fields_deserializes() {
        let row: crate::api::types::SessionRow =
            serde_json::from_str(r#"{"id":"s","status":"running"}"#).unwrap();
        assert!(row.context.is_none() && row.tasks.is_empty());
        let row: crate::api::types::SessionRow = serde_json::from_str(
            r#"{"id":"s","status":"running","context":{"tokens":1,"window":2,"percent":50.0,"compactions":1,"lastCompactedAt":9},"tasks":[{"id":"1","subject":"x","status":"pending"}]}"#,
        )
        .unwrap();
        assert_eq!(row.context.unwrap().compactions, 1);
        assert_eq!(row.tasks.len(), 1);
    }
}
