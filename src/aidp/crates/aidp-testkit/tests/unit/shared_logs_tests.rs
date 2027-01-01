use super::*;

#[test]
fn an_event_of_another_thread_is_captured() {
    install_shared_subscriber();
    install_shared_subscriber();
    std::thread::spawn(|| tracing::info!(marker = "from-a-thread", "shared"))
        .join()
        .unwrap();
    assert!(shared_log_lines()
        .iter()
        .any(|line| line["fields"]["marker"] == "from-a-thread"));
}
