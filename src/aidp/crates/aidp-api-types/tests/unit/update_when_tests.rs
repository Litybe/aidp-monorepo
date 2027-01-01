use super::*;

#[test]
fn every_label_reads_back_as_its_wire_spelling() {
    for label in UpdateWhen::LABELS {
        let when = UpdateWhen::from_label(label).expect("known label");
        assert_eq!(serde_json::to_value(when).unwrap(), *label);
    }
    assert_eq!(UpdateWhen::from_label("later"), None);
}
