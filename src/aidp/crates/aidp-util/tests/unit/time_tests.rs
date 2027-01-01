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

#[test]
fn rows_of_the_older_forms_read_and_keep_their_text_order_next_to_new_ones() {
    let older = [
        "2026-12-22T09:59:59Z",
        "2026-12-22T10:00:00.100000001+00:00",
    ];
    let new = iso_of_millis(millis_of("2026-12-22T10:00:00.200Z").unwrap()).unwrap();
    for old in older {
        assert!(millis_of(old) < millis_of(&new), "{old}");
        assert!(old < new.as_str(), "{old}");
    }
    assert!(new.as_str() < "2026-12-22T10:00:00.300000000+00:00");
}
