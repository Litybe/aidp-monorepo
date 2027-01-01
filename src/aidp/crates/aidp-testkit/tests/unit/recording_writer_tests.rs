use super::*;

#[test]
fn the_text_of_every_clone_is_shared() {
    let writer = RecordingWriter::default();
    assert_eq!(writer.text(), "");
    writer.clone().write_all(b"one ").unwrap();
    writer.clone().write_all(&[0xff]).unwrap();
    assert_eq!(writer.text(), "one \u{fffd}");
}
