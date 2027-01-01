use super::*;
use aidp_testkit::strings::strings;
use std::cell::RefCell;

const FAIL_ONE: &str = "Game.One";
const FAIL_TWO: &str = "Game.Two";
const KNOWN: &str = "Game.Known";
const MAX_RERUNS: u32 = 2;

fn known() -> HashSet<String> {
    HashSet::from([KNOWN.to_string()])
}

#[test]
fn a_test_that_passes_on_rerun_is_flaky_and_one_that_never_does_is_ko() {
    let calls = RefCell::new(0);
    let outcome = triage(
        &strings(&[FAIL_ONE, FAIL_TWO, KNOWN]),
        &known(),
        MAX_RERUNS,
        |reran| {
            *calls.borrow_mut() += 1;
            assert!(!reran.contains(&KNOWN.to_string()));
            Ok(strings(&[FAIL_TWO]))
        },
    )
    .unwrap();
    assert_eq!(outcome.flaky, strings(&[FAIL_ONE]));
    assert_eq!(outcome.ko, strings(&[FAIL_TWO]));
    assert_eq!(outcome.known_failures, strings(&[KNOWN]));
    assert_eq!(*calls.borrow(), MAX_RERUNS as usize);
}

#[test]
fn more_than_five_failures_are_never_rerun() {
    let many: Vec<String> = (0..6).map(|index| format!("Game.T{index}")).collect();
    let outcome = triage(&many, &HashSet::new(), MAX_RERUNS, |_| {
        panic!("no rerun expected")
    })
    .unwrap();
    assert_eq!(outcome.ko, many);
    assert!(outcome.flaky.is_empty());
}

#[test]
fn no_reruns_allowed_keeps_every_failure_ko() {
    let outcome = triage(&strings(&[FAIL_ONE]), &HashSet::new(), 0, |_| {
        panic!("no rerun expected")
    })
    .unwrap();
    assert_eq!(outcome.ko, strings(&[FAIL_ONE]));
}

#[test]
fn a_rerun_error_is_propagated() {
    let result = triage(&strings(&[FAIL_ONE]), &HashSet::new(), 1, |_| {
        Err(UnityError::Timeout { seconds: 1 })
    });
    assert!(matches!(result, Err(UnityError::Timeout { seconds: 1 })));
}
