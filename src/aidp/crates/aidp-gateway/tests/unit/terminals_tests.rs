use super::{TermChunk, TermStream, TerminalError, TerminalManager, SCROLLBACK_CAP, SUB_CAP};
use std::sync::mpsc::TryRecvError;

#[test]
fn a_subscriber_gets_every_byte_and_the_exit_whenever_it_joins() {
    let mut stream = TermStream::default();
    stream.push(b"before");

    let (replay, alive, _, rx) = stream.subscribe();
    stream.push(b"after");
    stream.finish(Some(7));

    assert_eq!(replay, b"before");
    assert!(alive);
    assert!(matches!(rx.try_recv(), Ok(TermChunk::Data(data)) if data == b"after"));
    assert!(matches!(rx.try_recv(), Ok(TermChunk::Exit(Some(7)))));

    let (replay, alive, exit_code, rx) = stream.subscribe();
    assert_eq!(replay, b"beforeafter");
    assert!(!alive);
    assert_eq!(exit_code, Some(7));
    assert!(rx.try_recv().is_err());
}

#[test]
fn a_subscriber_that_falls_behind_is_closed_after_what_it_was_sent() {
    let mut stream = TermStream::default();
    let (_, _, _, rx) = stream.subscribe();

    for _ in 0..=SUB_CAP {
        stream.push(b"x");
    }

    for _ in 0..SUB_CAP {
        assert!(matches!(rx.try_recv(), Ok(TermChunk::Data(data)) if data == b"x"));
    }
    assert!(matches!(rx.try_recv(), Err(TryRecvError::Disconnected)));
    assert!(stream.subs.is_empty());
}

#[test]
fn the_scrollback_keeps_only_the_last_bytes() {
    let mut stream = TermStream::default();
    stream.push(&vec![b'a'; SCROLLBACK_CAP]);
    stream.push(b"bc");

    let (replay, ..) = stream.subscribe();
    assert_eq!(replay.len(), SCROLLBACK_CAP);
    assert!(replay.starts_with(b"aa"));
    assert!(replay.ends_with(b"abc"));

    let mut huge = vec![b'd'; SCROLLBACK_CAP];
    huge.push(b'e');
    stream.push(&huge);

    let (replay, ..) = stream.subscribe();
    assert_eq!(replay, huge[1..]);
}

#[test]
fn an_unknown_terminal_is_a_typed_not_found() {
    let refused = TerminalManager::default().write_input("term-none", b"x");

    assert!(matches!(refused, Err(TerminalError::NotFound)));
    assert_eq!(TerminalError::NotFound.to_string(), "terminal not found");
}
