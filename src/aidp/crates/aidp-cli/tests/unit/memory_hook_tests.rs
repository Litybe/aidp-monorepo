use super::deadline_passed;
use std::time::Duration;

#[test]
fn the_deadline_is_reached_exactly_at_its_value() {
    let deadline = Duration::from_secs(8);
    assert!(!deadline_passed(Duration::from_millis(7999), deadline));
    assert!(deadline_passed(deadline, deadline));
    assert!(deadline_passed(Duration::from_secs(9), deadline));
}
