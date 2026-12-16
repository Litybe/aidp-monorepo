use super::*;
use crate::testing::sample_ticket;

#[test]
fn set_replaces_the_label_and_none_drops_it() {
    let mut ticket = sample_ticket("LOC-1", "svc");
    ticket.labels = vec!["bug".to_string(), "complexity:small".to_string()];
    assert_eq!(of(&ticket), Some("small"));
    set(&mut ticket, Some("large")).unwrap();
    assert_eq!(ticket.labels, ["bug", "complexity:large"]);
    set(&mut ticket, None).unwrap();
    assert_eq!(ticket.labels, ["bug"]);
    assert_eq!(of(&ticket), None);
}

#[test]
fn an_unknown_size_is_refused_and_changes_nothing() {
    let mut ticket = sample_ticket("LOC-1", "svc");
    assert!(set(&mut ticket, Some("huge")).is_err());
    assert!(ticket.labels.is_empty());
}
