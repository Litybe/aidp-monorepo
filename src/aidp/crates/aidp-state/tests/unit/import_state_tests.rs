use super::*;
use crate::models::constants::import_state::FAILURE_LIMIT;

const KIND: &str = "runs:/vault/Pipelines";
const ERROR: &str = "disk image is malformed";

fn database() -> StateDb {
    StateDb::open_in_memory().unwrap()
}

fn paths() -> Vec<String> {
    vec!["/vault/Pipelines/a".to_string()]
}

#[test]
fn identical_failures_give_up_only_at_the_limit() {
    let database = database();
    for attempt in 1..FAILURE_LIMIT {
        assert!(
            !note_failure(&database, KIND, ERROR, &paths()).unwrap(),
            "{attempt}"
        );
        assert!(failure(&database, KIND).unwrap().is_none());
    }
    assert!(note_failure(&database, KIND, ERROR, &paths()).unwrap());
    let given_up = failure(&database, KIND).unwrap().unwrap();
    assert_eq!(given_up.kind, KIND);
    assert_eq!(given_up.error, ERROR);
    assert_eq!(given_up.paths, paths());
    assert_eq!(given_up.attempts, FAILURE_LIMIT);
}

#[test]
fn a_different_error_restarts_the_count_and_a_success_forgets_it() {
    let database = database();
    note_failure(&database, KIND, ERROR, &paths()).unwrap();
    note_failure(&database, KIND, ERROR, &paths()).unwrap();
    assert!(!note_failure(&database, KIND, "another error", &paths()).unwrap());
    note_failure(&database, KIND, ERROR, &paths()).unwrap();
    note_success(&database, KIND).unwrap();
    for _ in 1..FAILURE_LIMIT {
        assert!(!note_failure(&database, KIND, ERROR, &paths()).unwrap());
    }
}

#[test]
fn a_retry_clears_every_given_up_import_and_lists_them_before() {
    let database = database();
    for kind in [KIND, "flows:/vault"] {
        for _ in 0..FAILURE_LIMIT {
            note_failure(&database, kind, ERROR, &paths()).unwrap();
        }
    }
    assert_eq!(failures(&database).unwrap().len(), 2);
    assert_eq!(clear_failures(&database).unwrap(), 2);
    assert!(failures(&database).unwrap().is_empty());
    assert!(failure(&database, KIND).unwrap().is_none());
}

#[test]
fn an_unreadable_given_up_record_is_warned_with_its_key() {
    let database = database();
    database
        .write(|transaction| {
            Ok(meta_set(
                transaction,
                &format!("{FAILED_PREFIX}{KIND}"),
                "{",
            )?)
        })
        .unwrap();

    let logs = crate::captured_logs::logs_of(|| {
        assert!(failure(&database, KIND).unwrap().is_none());
        assert!(failures(&database).unwrap().is_empty());
    });

    assert_eq!(logs.matches("unreadable import record ignored").count(), 2);
    assert!(logs.contains(KIND));
}
