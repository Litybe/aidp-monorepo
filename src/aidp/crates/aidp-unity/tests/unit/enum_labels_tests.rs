use crate::models::enums::{CowHydrateAction, CowInterlockStatus};

#[test]
fn cow_report_spellings_are_frozen() {
    assert_eq!(CowHydrateAction::LABELS, ["hydrated", "kept"]);
    assert_eq!(
        CowInterlockStatus::LABELS,
        ["closed", "busy", "unavailable"]
    );
}
