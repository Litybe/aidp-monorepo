//! Worktree states are read a few at a time.

use super::read_in_batches;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

#[test]
fn states_are_read_a_batch_at_a_time_in_order_and_a_panic_drops_only_its_row() {
    let running = AtomicUsize::new(0);
    let peak = AtomicUsize::new(0);
    let items = (0..10)
        .map(|index| (PathBuf::from(format!("w{index}")), index))
        .collect();

    let read = read_in_batches(items, 3, |_, index| {
        let now = running.fetch_add(1, Ordering::SeqCst) + 1;
        peak.fetch_max(now, Ordering::SeqCst);
        std::thread::sleep(Duration::from_millis(5));
        running.fetch_sub(1, Ordering::SeqCst);
        assert_ne!(index, 4, "unreadable worktree");
        index
    });

    assert_eq!(read, vec![0, 1, 2, 3, 5, 6, 7, 8, 9]);
    assert!(peak.load(Ordering::SeqCst) <= 3);
}
