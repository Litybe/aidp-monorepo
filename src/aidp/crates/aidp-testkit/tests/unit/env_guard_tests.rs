use super::*;
use std::panic;

#[test]
fn env_guard_restores_after_panic() {
    const TEST_KEY: &str = "AIDP_TESTKIT_PROBE";

    // Record the prior value
    let prior = std::env::var_os(TEST_KEY);

    // Set a value, panic inside the guard, and verify restoration
    let result = panic::catch_unwind(panic::AssertUnwindSafe(|| {
        let _guard = EnvGuard::set(TEST_KEY, "test_value");

        // Verify the value was set
        assert_eq!(std::env::var(TEST_KEY).unwrap(), "test_value");

        panic!("Intentional panic for testing");
    }));

    assert!(result.is_err(), "Expected panic to occur");

    // After the guard is dropped, the prior value should be restored
    let after = std::env::var_os(TEST_KEY);
    assert_eq!(
        prior, after,
        "Environment variable should be restored to prior value after panic"
    );
}

#[test]
#[should_panic(expected = "Intentional panic for testing")]
fn env_guard_poisons_nothing_a() {
    const TEST_KEY: &str = "AIDP_TESTKIT_POISON_TEST";

    // Take a guard on the key and panic while holding it
    let _guard = EnvGuard::set(TEST_KEY, "value_a");

    panic!("Intentional panic for testing");
}

#[test]
fn env_guard_poisons_nothing_b() {
    const TEST_KEY: &str = "AIDP_TESTKIT_POISON_TEST";

    // This test should run after env_guard_poisons_nothing_a panicked
    // and successfully take the guard without PoisonError
    let _guard = EnvGuard::set(TEST_KEY, "value_b");

    // If we get here, the lock was not poisoned
    assert_eq!(std::env::var(TEST_KEY).unwrap(), "value_b");
}

#[test]
fn nested_env_guards_on_one_thread_do_not_deadlock() {
    const OUTER_KEY: &str = "AIDP_TESTKIT_NESTED_OUTER";
    const INNER_KEY: &str = "AIDP_TESTKIT_NESTED_INNER";
    let outer = EnvGuard::set(OUTER_KEY, "outer");
    let inner = EnvGuard::set(INNER_KEY, "inner");
    assert_eq!(std::env::var(OUTER_KEY).unwrap(), "outer");
    assert_eq!(std::env::var(INNER_KEY).unwrap(), "inner");
    drop(inner);
    assert!(std::env::var_os(INNER_KEY).is_none());
    assert_eq!(std::env::var(OUTER_KEY).unwrap(), "outer");
    drop(outer);
    assert!(std::env::var_os(OUTER_KEY).is_none());
}
