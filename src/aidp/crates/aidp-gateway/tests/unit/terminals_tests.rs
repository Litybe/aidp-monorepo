use super::{TermChunk, TermStream};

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
