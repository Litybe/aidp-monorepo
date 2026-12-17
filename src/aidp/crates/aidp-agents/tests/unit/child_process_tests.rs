use super::*;
use std::io::Cursor;

#[test]
fn tail_chars_keeps_the_last_characters() {
    assert_eq!(tail_chars("abcdef", 3), "def");
    assert_eq!(tail_chars("ab", 5), "ab");
}

#[test]
fn wait_for_child_returns_the_exit_code_and_empties_the_slot() {
    let slot = Mutex::new(Some(0_u8));
    let code = wait_for_child(&slot, |polls| {
        *polls += 1;
        Ok((*polls == 2).then_some(7))
    });
    assert_eq!(code, Some(7));
    assert!(slot.lock().unwrap().is_none());
}

#[test]
fn wait_for_child_is_none_for_an_empty_slot_or_a_failed_poll() {
    let empty: Mutex<Option<u8>> = Mutex::new(None);
    assert_eq!(wait_for_child(&empty, |_| Ok(Some(0))), None);
    let failing = Mutex::new(Some(0_u8));
    let failed = wait_for_child(&failing, |_| Err(std::io::Error::other("poll")));
    assert_eq!(failed, None);
}

#[test]
fn collect_stderr_keeps_a_redacted_tail() {
    let stderr = Box::new(Cursor::new(b"token=SECRETVALUE failed".to_vec()));
    let tail = collect_stderr(stderr, vec!["SECRETVALUE".to_string()], "test stderr");
    let tail = tail.join().unwrap();
    assert!(!tail.contains("SECRETVALUE"));
    assert!(tail.contains("failed"));
}
