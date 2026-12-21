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
"opus":{"input":15.0,"output":75.0,"cache_write_5m":0,"cache_write_1h":0,"cache_read":0},
"opus-5-5":{"input":4.0,"output":20.0,"cache_write_5m":0,"cache_write_1h":0,"cache_read":0},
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
fn tier_key_longest_key_wins() {
    let table = super::PriceTable::from_json(EXTRA_TIER_GRID);
    assert_eq!(table.tier_key("claude-opus-5-5"), "opus-5-5");
    assert_eq!(table.tier_key("claude-opus-4-8"), "opus");
}

#[test]
fn tier_key_unknown_id_prices_at_zero() {
    let table = super::PriceTable::from_json(EXTRA_TIER_GRID);
    let key = table.tier_key("gpt-4");
    assert_eq!(key, "unknown");
    assert_eq!(table.price(key).input, 0.0);
}

#[test]
fn tier_key_on_embedded_grid_matches_legacy_tier() {
    let table = super::PriceTable::embedded();
    for id in [
        "claude-haiku-4",
        "claude-sonnet-5",
        "claude-sonnet-5-6",
        "claude-opus-4-8",
        "claude-opus-5",
        "claude-opus-5-5",
        "claude-opus-5-6",
        "claude-fable-5-1",
        "gpt-4",
    ] {
        assert_eq!(table.tier_key(id), super::tier(id).as_str(), "{id}");
    }
}
