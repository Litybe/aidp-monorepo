use super::*;
use std::io::Cursor;

struct Child(Vec<std::io::Result<Option<i32>>>);

impl SpawnedChild for Child {
    fn take_stdout(&mut self) -> Option<Box<dyn Read + Send>> {
        None
    }
    fn take_stdin(&mut self) -> Option<Box<dyn std::io::Write + Send>> {
        None
    }
    fn id(&self) -> Option<u32> {
        None
    }
    fn wait(&mut self) -> std::io::Result<i32> {
        Ok(0)
    }
    fn try_wait(&mut self) -> std::io::Result<Option<i32>> {
        self.0.remove(0)
    }
    fn kill(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn slot(polls: Vec<std::io::Result<Option<i32>>>) -> Mutex<Option<Box<dyn SpawnedChild>>> {
    Mutex::new(Some(Box::new(Child(polls))))
}

#[test]
fn wait_for_child_returns_the_exit_code_and_empties_the_slot() {
    let running = slot(vec![Ok(None), Ok(Some(7))]);
    assert_eq!(wait_for_child(&running), Some(7));
    assert!(lock(&running).is_none());
}

#[test]
fn wait_for_child_is_none_for_an_empty_slot_or_a_failed_poll() {
    assert_eq!(wait_for_child(&Mutex::new(None)), None);
    let failing = slot(vec![Err(std::io::Error::other("poll"))]);
    assert_eq!(wait_for_child(&failing), None);
}

#[test]
fn stderr_keeps_a_redacted_tail_and_hands_out_complete_lines() {
    let text = format!(
        "{}\nkey SECRETVALUE\nrest",
        "x".repeat(2 * STDERR_TAIL_CHARS)
    );
    let (sender, lines) = mpsc::channel();
    let tail = collect_stderr_lines(
        Box::new(Cursor::new(text.into_bytes())),
        vec!["SECRETVALUE".to_string()],
        "test stderr",
        move |line| {
            let _ = sender.send(line.to_string());
        },
    )
    .join()
    .unwrap();
    assert!(
        tail.ends_with("rest") && !tail.contains("SECRETVALUE"),
        "{tail}"
    );
    let lines: Vec<String> = lines.iter().collect();
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[1], "key SECRETVALUE");
}

fn stderr_of(text: String, secret: &str) -> (String, Vec<String>) {
    let (sender, lines) = mpsc::channel();
    let tail = collect_stderr_lines(
        Box::new(Cursor::new(text.into_bytes())),
        vec![secret.to_string()],
        "test stderr",
        move |line| {
            let _ = sender.send(line.to_string());
        },
    )
    .join()
    .unwrap();
    (tail, lines.iter().collect())
}

#[test]
fn a_secret_straddling_the_tail_cut_leaves_no_suffix() {
    let text = format!("SECRETVALUE{}", "y".repeat(STDERR_TAIL_CHARS - 5));
    let (tail, _) = stderr_of(text, "SECRETVALUE");
    assert!(!tail.contains("VALUE"), "{tail}");
}

#[test]
fn a_character_split_between_two_reads_stays_whole() {
    let line = format!("{}\u{e9}", "a".repeat(STDERR_READ_BYTES - 1));
    let (_, lines) = stderr_of(format!("{line}\n"), "SECRETVALUE");
    assert_eq!(lines, [line]);
}

#[test]
fn an_endless_line_is_not_held_nor_handed_out() {
    let text = format!("{}\nnext\n", "z".repeat(2 * STDERR_LINE_BYTES));
    let (tail, lines) = stderr_of(text, "SECRETVALUE");
    assert_eq!(lines, ["next"]);
    assert!(tail.ends_with("next\n"), "{tail}");
}

#[test]
fn a_collector_whose_pipe_stays_open_is_not_waited_for() {
    let (held, pipe) = mpsc::channel::<()>();
    let collector = thread::spawn(move || {
        let _ = pipe.recv();
        "late".to_string()
    });
    assert_eq!(join_within(Some(collector), Duration::from_millis(100)), "");
    drop(held);
    let done = thread::spawn(|| "tail".to_string());
    assert_eq!(join_within(Some(done), Duration::from_secs(5)), "tail");
}
