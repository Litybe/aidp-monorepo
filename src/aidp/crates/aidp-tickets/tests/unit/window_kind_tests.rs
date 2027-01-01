use super::WindowKind;

#[test]
fn the_short_key_is_the_stored_spelling() {
    for window in [WindowKind::FiveHour, WindowKind::SevenDay] {
        let stored = serde_json::to_string(&window).unwrap_or_default();
        assert_eq!(stored, format!("\"{}\"", window.short_key()));
    }
}
