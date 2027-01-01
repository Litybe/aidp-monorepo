use super::*;

#[test]
fn a_stage_signal_reference_gives_its_stage_and_property() {
    assert_eq!(
        parse_stage_signal("{{ stages.scan.signals.files }}"),
        Some(("scan".to_string(), "files".to_string()))
    );
    assert_eq!(parse_stage_signal("stages.scan.outputs.files"), None);
    assert_eq!(parse_stage_signal("stages..signals.files"), None);
}
