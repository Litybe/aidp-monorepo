use super::*;
use serde_json::json;

#[test]
fn the_route_field_wins() {
    let ticket = json!({ "route": "Art", "labels": ["route:map"], "template": "dev-unity" });
    assert_eq!(route_of_value(&ticket, "aidp:"), Some(BudgetRoute::Art));
}

#[test]
fn a_route_label_is_read_when_there_is_no_field() {
    let ticket = json!({ "labels": ["bug", "aidp:route:doc"], "template": "dev-unity" });
    assert_eq!(route_of_value(&ticket, "aidp:"), Some(BudgetRoute::Doc));
}

#[test]
fn the_template_is_the_last_resort() {
    assert_eq!(
        route_of_value(&json!({ "template": "pixelart" }), "aidp:"),
        Some(BudgetRoute::Art)
    );
    assert_eq!(
        route_of_value(&json!({ "template": "dev-unity" }), "aidp:"),
        Some(BudgetRoute::Code)
    );
    assert_eq!(
        route_of_value(&json!({ "template": "map-room" }), "aidp:"),
        Some(BudgetRoute::Map)
    );
    assert_eq!(
        route_of_value(&json!({ "template": "study" }), "aidp:"),
        None
    );
}

#[test]
fn an_unknown_route_value_falls_through() {
    let ticket = json!({ "route": "video", "template": "dev-unity" });
    assert_eq!(route_of_value(&ticket, "aidp:"), Some(BudgetRoute::Code));
}

#[test]
fn the_stage_templates_of_the_game_flows_have_a_route() {
    assert_eq!(route_of_template("art-produce"), Some(BudgetRoute::Art));
    assert_eq!(route_of_template("art-fix"), Some(BudgetRoute::Art));
    assert_eq!(
        route_of_template("unity-implement"),
        Some(BudgetRoute::Code)
    );
    assert_eq!(route_of_template("unity-review"), Some(BudgetRoute::Code));
}

#[test]
fn the_audio_route_is_read_from_a_label_and_from_the_template() {
    let ticket = json!({ "labels": ["route:audio"], "template": "dev-unity" });
    assert_eq!(route_of_value(&ticket, "aidp:"), Some(BudgetRoute::Audio));
    assert_eq!(route_of_template("audio-produce"), Some(BudgetRoute::Audio));
    assert_eq!(BudgetRoute::parse("audio"), Some(BudgetRoute::Audio));
}

#[test]
fn a_route_label_follows_the_configured_prefix() {
    let ticket = json!({ "labels": ["pxl:route:art"] });
    assert_eq!(route_of_value(&ticket, "pxl:"), Some(BudgetRoute::Art));
    assert_eq!(route_of_value(&ticket, "aidp:"), None);
}
