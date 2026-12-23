use super::*;

const MILLIS: i64 = 1_798_000_000_123;

#[test]
fn an_instant_survives_the_round_trip() {
    let text = iso_of_millis(MILLIS).unwrap();
    assert!(text.ends_with(".123Z"), "{text}");
    assert_eq!(millis_of(&text), Some(MILLIS));
}

#[test]
fn an_offset_is_read_and_garbage_is_refused() {
    assert_eq!(
        millis_of("2026-12-22T11:00:00+01:00"),
        millis_of("2026-12-22T10:00:00Z")
    );
    assert_eq!(millis_of("yesterday"), None);
}
