//! Value parsers of the command line options.

use aidp_core::cost::repricing::{
    ALL_BASELINES_SELECTOR, BASELINE_LABEL_PREFIX, COUNTERFACTUAL_BASELINES,
};

/// Lower bound of `git outcomes --overlap`.
const OVERLAP_MIN: f32 = 0.0;
/// Upper bound of `git outcomes --overlap`.
const OVERLAP_MAX: f32 = 1.0;
/// Smallest accepted `git outcomes --window`.
const WINDOW_MIN: usize = 1;

/// Parses `--baseline`: `all`, or a baseline or price-grid tier with or without its `all-` prefix.
pub fn parse_baseline(raw: &str) -> Result<String, String> {
    let labels = COUNTERFACTUAL_BASELINES.iter().map(|known| known.label());
    let models = COUNTERFACTUAL_BASELINES.iter().map(|known| known.model());
    let accepted: Vec<String> = std::iter::once(ALL_BASELINES_SELECTOR.to_string())
        .chain(labels)
        .chain(models.map(str::to_string))
        .collect();
    let tier = raw.strip_prefix(BASELINE_LABEL_PREFIX).unwrap_or(raw);
    if accepted.iter().any(|value| value == raw)
        || aidp_core::cost::PriceTable::from_env_or_embedded().has_tier(tier)
    {
        return Ok(raw.to_string());
    }
    Err(format!("expected one of {}", accepted.join(", ")))
}

/// Parses `--overlap` as a fraction in `0..=1`, naming the range on failure.
pub fn parse_overlap(raw: &str) -> Result<f32, String> {
    let value: f32 = raw.parse().map_err(|_| {
        format!("`{raw}` is not a number; expected a value in {OVERLAP_MIN}..={OVERLAP_MAX}")
    })?;
    if (OVERLAP_MIN..=OVERLAP_MAX).contains(&value) {
        Ok(value)
    } else {
        Err(format!(
            "`{raw}` is out of range; expected a value in {OVERLAP_MIN}..={OVERLAP_MAX}"
        ))
    }
}

/// Parses `--window` as a whole number of at least 1.
pub fn parse_window(raw: &str) -> Result<usize, String> {
    let value: usize = raw.parse().map_err(|_| {
        format!("`{raw}` is not a whole number; expected a value of at least {WINDOW_MIN}")
    })?;
    if value >= WINDOW_MIN {
        Ok(value)
    } else {
        Err(format!(
            "`{raw}` is too small; expected a value of at least {WINDOW_MIN}"
        ))
    }
}

/// Parses one `key=value` pair, refusing an empty key. The value may be empty
/// and may itself contain `=`.
pub fn parse_key_value(raw: &str) -> Result<(String, String), String> {
    let (key, value) = raw
        .split_once('=')
        .ok_or_else(|| format!("`{raw}` must be key=value"))?;
    if key.trim().is_empty() {
        return Err(format!("`{raw}` has an empty key; expected key=value"));
    }
    Ok((key.to_string(), value.to_string()))
}
