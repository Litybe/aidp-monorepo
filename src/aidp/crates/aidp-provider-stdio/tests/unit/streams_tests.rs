use super::*;
use std::io::Cursor;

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
