use crate::models::enums::GeminiSeverity;

#[test]
fn severity_spellings_are_frozen() {
    assert_eq!(GeminiSeverity::LABELS, ["warning", "error"]);
}
