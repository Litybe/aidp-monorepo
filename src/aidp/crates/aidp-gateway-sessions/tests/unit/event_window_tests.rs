use super::*;
use serde_json::json;

fn event(index: usize) -> Value {
    json!({ "n": index })
}

fn push(window: &mut EventWindow, event: Value) {
    let size = event.to_string().len();
    window.push(event, size);
}

#[test]
fn the_window_keeps_only_the_most_recent_events_and_counts_the_rest() {
    let mut window = EventWindow::default();
    let pushed = MAX_LIVE_EVENTS + 250;
    for index in 0..pushed {
        push(&mut window, event(index));
    }
    assert_eq!(window.len(), MAX_LIVE_EVENTS);
    assert_eq!(window.total(), pushed);
    assert_eq!(window.first_index(), 250);
    assert_eq!(window.since(250, 2), Some(vec![event(250), event(251)]));
    assert_eq!(window.since(249, 2), None);
    assert_eq!(window.since(pushed, 5), Some(Vec::new()));
    assert_eq!(window.snapshot().last(), Some(&event(pushed - 1)));
}

#[test]
fn the_window_drops_old_events_over_the_byte_bound_but_keeps_the_newest() {
    let mut window = EventWindow::default();
    let big = "x".repeat(MAX_LIVE_EVENT_BYTES / 3);
    for index in 0..5 {
        push(&mut window, json!({ "n": index, "text": big }));
    }
    assert!(window.len() <= 3);
    assert_eq!(window.total(), 5);
    let huge = "y".repeat(MAX_LIVE_EVENT_BYTES * 2);
    push(&mut window, json!({ "text": huge }));
    assert_eq!(window.len(), 1);
    assert_eq!(window.total(), 6);
    assert!(!window.is_empty());
}
