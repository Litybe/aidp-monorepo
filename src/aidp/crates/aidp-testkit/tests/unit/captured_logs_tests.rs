use super::*;

#[test]
fn only_events_up_to_the_level_are_kept() {
    let logs = captured_logs(Level::WARN, || {
        tracing::warn!("kept");
        tracing::info!("dropped");
    });
    assert!(logs.contains("WARN") && logs.contains("kept"), "{logs}");
    assert!(!logs.contains("dropped"), "{logs}");
}
