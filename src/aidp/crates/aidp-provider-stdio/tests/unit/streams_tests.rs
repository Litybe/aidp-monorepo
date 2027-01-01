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

#[test]
fn lines_are_read_until_stdout_ends_or_the_reader_breaks() {
    let (sender, lines) = mpsc::channel();
    sender.send(b"first".to_vec()).unwrap();
    sender.send(b"second".to_vec()).unwrap();
    drop(sender);
    let mut seen = Vec::new();
    let broke = read_until_end(
        &lines,
        || false,
        |line, _| {
            seen.extend(line.map(<[u8]>::to_vec));
            ControlFlow::<()>::Continue(())
        },
    );
    assert_eq!(broke, None);
    assert_eq!(seen, [b"first".to_vec(), b"second".to_vec()]);
    let (_open, silent) = mpsc::channel();
    let gone = read_until_end(&silent, || true, |_, _| ControlFlow::<()>::Continue(()));
    assert_eq!(gone, None);
    let broke = read_until_end(&silent, || false, |_, exited| ControlFlow::Break(exited));
    assert_eq!(broke, Some(false));
}

#[test]
fn a_usage_run_tells_a_timeout_from_a_failed_exit_and_keeps_what_was_printed() {
    let ended = |code| {
        usage_end(BoundedOutput {
            code,
            stdout: b"limits".to_vec(),
            stderr: Vec::new(),
        })
    };
    assert!(matches!(ended(Some(0)), Ok(stdout) if stdout == "limits"));
    assert!(matches!(ended(Some(2)), Err(UsageError::Failed { stdout }) if stdout == "limits"));
    assert!(matches!(ended(None), Err(UsageError::TimedOut { stdout }) if stdout == "limits"));
}
