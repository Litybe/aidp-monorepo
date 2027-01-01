use super::*;

#[test]
fn a_zero_timeout_still_probes_once() {
    assert_eq!(wait_for("value", Duration::ZERO, || Some(7)), 7);
    assert!(holds_within(Duration::ZERO, || true));
    assert!(!holds_within(Duration::ZERO, || false));
}

#[test]
fn a_condition_that_turns_true_is_waited_for() {
    let mut calls = 0;
    wait_until("third call", Duration::from_secs(5), || {
        calls += 1;
        calls == 3
    });
    assert_eq!(calls, 3);
}

#[test]
#[should_panic(expected = "never true")]
fn a_timeout_names_what_was_awaited() {
    wait_until("never true", Duration::ZERO, || false);
}

#[test]
fn draining_stops_at_the_accepted_value() {
    let (sender, receiver) = std::sync::mpsc::channel();
    for value in [1, 2, 3] {
        sender.send(value).unwrap();
    }
    let seen = drain_until(&receiver, Duration::from_secs(5), |value| *value == 2);
    assert_eq!(seen, [1, 2]);
}

#[test]
#[should_panic(expected = "timed out; seen so far: [1]")]
fn draining_a_closed_channel_lists_what_came() {
    let (sender, receiver) = std::sync::mpsc::channel();
    sender.send(1).unwrap();
    drop(sender);
    drain_until(&receiver, Duration::from_secs(5), |_| false);
}
