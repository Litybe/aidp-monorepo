use crate::models::enums::route_kind::RouteKind;
use crate::models::enums::unenforced_rules::UnenforcedRules;

#[test]
fn config_spellings_are_frozen() {
    assert_eq!(RouteKind::LABELS, ["stage", "session", "delegation"]);
    assert_eq!(UnenforcedRules::LABELS, ["refuse", "allow"]);
}
