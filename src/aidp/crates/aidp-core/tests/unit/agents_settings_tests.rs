use super::*;

#[test]
fn a_control_character_makes_a_model_name_fall_back() {
    let settings = AgentsSettings {
        distill_model: "a\u{1}b".to_string(),
        ..AgentsSettings::default()
    };
    assert_eq!(settings.distill_model(), DEFAULT_DISTILL_MODEL);
}
