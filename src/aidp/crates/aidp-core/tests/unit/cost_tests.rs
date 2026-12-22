use super::{parse_prices, PricesOrigin, EMBEDDED_PRICES_JSON};
use crate::models::constants::cost::MODEL_PRICES_ENV;
use std::path::PathBuf;

const INVALID_PRICES_JSON: &str = include_str!("../fixtures/prices/invalid-prices.json");
const INVALID_PRICES_FILE_NAME: &str = "bad-prices.json";

#[test]
fn invalid_override_grid_names_the_env_var_and_absolute_path() {
    let absolute_path: PathBuf = std::env::temp_dir().join(INVALID_PRICES_FILE_NAME);
    let origin = PricesOrigin::Override(absolute_path.clone());

    let Err(error) = parse_prices(INVALID_PRICES_JSON, &origin) else {
        panic!("an invalid grid must be refused");
    };

    assert!(error.contains(&format!("{MODEL_PRICES_ENV}=")), "{error}");
    assert!(
        error.contains(&absolute_path.display().to_string()),
        "{error}"
    );
}

#[test]
fn embedded_grid_parses() {
    let grid = parse_prices(EMBEDDED_PRICES_JSON, &PricesOrigin::Embedded)
        .expect("the embedded grid must parse");

    assert!(!grid.pricing_version.is_empty());
}

const EXTRA_TIER_GRID: &str = r#"{"pricing_version":"t","tiers":{
"sonnet":{"input":3.0,"output":15.0,"cache_write_5m":0,"cache_write_1h":0,"cache_read":0},
"sonnet-5-5":{"input":2.0,"output":10.0,"cache_write_5m":0,"cache_write_1h":0,"cache_read":0},
"opus":{"input":15.0,"output":75.0,"cache_write_5m":0,"cache_write_1h":0,"cache_read":0},
"opus-5":{"input":10.0,"output":50.0,"cache_write_5m":0,"cache_write_1h":0,"cache_read":0},
"opus-5-5":{"input":4.0,"output":20.0,"cache_write_5m":0,"cache_write_1h":0,"cache_read":0},
"gemini-4":{"input":1.0,"output":5.0,"cache_write_5m":0,"cache_write_1h":0,"cache_read":0},
"gemini-4-neon":{"input":1.5,"output":7.5,"cache_write_5m":0,"cache_write_1h":0,"cache_read":0},
"zeta":{"input":7.0,"output":9.0,"cache_write_5m":0,"cache_write_1h":0,"cache_read":0},
"unknown":{"input":0,"output":0,"cache_write_5m":0,"cache_write_1h":0,"cache_read":0}}}"#;

#[test]
fn tier_key_prices_a_family_added_to_the_table() {
    let table = super::PriceTable::from_json(EXTRA_TIER_GRID);
    let key = table.tier_key("Claude-ZETA-1");
    assert_eq!(key, "zeta");
    assert_eq!(table.price(key).input, 7.0);
}

#[test]
fn tier_key_longest_key_wins_and_respects_version_boundaries() {
    let table = super::PriceTable::from_json(EXTRA_TIER_GRID);
    assert_eq!(table.tier_key("claude-opus-5-5"), "opus-5-5");
    assert_eq!(table.tier_key("claude-opus-5-5-high"), "opus-5-5");
    assert_eq!(table.tier_key("claude-opus-5-5-20260101"), "opus-5-5");
    assert_eq!(table.tier_key("claude-opus-5-7"), "opus");
    assert_eq!(table.tier_key("claude-opus-5"), "opus-5");
    assert_eq!(table.tier_key("claude-opus-5-high"), "opus-5");
    assert_eq!(table.tier_key("claude-opus-5-20260101"), "opus-5");
    assert_eq!(table.tier_key("claude-opus-4-8"), "opus");
    assert_eq!(table.tier_key("claude-sonnet-5-5"), "sonnet-5-5");
    assert_eq!(table.tier_key("claude-sonnet-5-55"), "sonnet");
    assert_eq!(table.tier_key("claude-sonnet-5-7"), "sonnet");
}

#[test]
fn tier_key_prices_present_gemini_and_marks_absent_unknown() {
    let table = super::PriceTable::from_json(EXTRA_TIER_GRID);
    assert_eq!(table.tier_key("gemini-4-neon"), "gemini-4-neon");
    assert_eq!(table.tier_key("gemini-4-neon-high"), "gemini-4-neon");
    assert_eq!(table.price("gemini-4-neon").input, 1.5);
    assert_eq!(table.tier_key("gemini-4.5-neon"), "unknown");
    assert_eq!(table.tier_key("gemini-9-absent"), "unknown");
}

#[test]
fn tier_key_unknown_id_prices_at_zero() {
    let table = super::PriceTable::from_json(EXTRA_TIER_GRID);
    let key = table.tier_key("gpt-4");
    assert_eq!(key, "unknown");
    assert_eq!(table.price(key).input, 0.0);
}

#[test]
fn tier_key_on_embedded_grid_matches_expected_tiers() {
    let table = super::PriceTable::embedded();
    for (id, expected) in [
        ("claude-haiku-4", "haiku"),
        ("claude-sonnet-5", "sonnet"),
        ("claude-sonnet-5-6", "sonnet-5-6"),
        ("claude-sonnet-5-6[1m]", "sonnet-5-6"),
        ("claude-opus-4-8", "opus"),
        ("claude-opus-5", "opus"),
        ("claude-opus-5-5", "opus-5-5"),
        ("claude-opus-5-6", "opus-5-6"),
        ("claude-opus-5-6[1m]", "opus-5-6"),
        ("claude-opus-5-6-1m", "opus-5-6"),
        ("claude-opus-5-6@20260101", "opus-5-6"),
        ("claude-fable-5-1", "fable"),
        ("gpt-4", "unknown"),
    ] {
        assert_eq!(table.tier_key(id), expected, "{id}");
    }
}
