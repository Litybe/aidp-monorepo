//! The columns of a ScriptableObject type and what looks wrong in its rows.

use super::kinds::ScriptableColumnKind;
use super::models::scriptable_column::ScriptableColumn;
use super::models::scriptable_row::ScriptableRow;
use super::scriptable_load::Loaded;
use aidp_core::cost::anomaly::median_of;
use std::collections::{BTreeSet, HashMap};

const ID_FIELDS: [&str; 3] = ["_id", "id", "m_Name"];
const MIN_ROWS_FOR_OUTLIER: usize = 4;
const OUTLIER_FACTOR: f64 = 3.0;

pub(super) fn columns_of(group: &[Loaded]) -> Vec<ScriptableColumn> {
    let mut order: Vec<String> = Vec::new();
    let mut kinds: HashMap<String, BTreeSet<ScriptableColumnKind>> = HashMap::new();
    for loaded in group {
        for (name, kind) in &loaded.kinds {
            if !kinds.contains_key(name) {
                order.push(name.clone());
            }
            kinds.entry(name.clone()).or_default().insert(*kind);
        }
    }
    order
        .into_iter()
        .map(|name| {
            let seen = &kinds[&name];
            let kind = if seen.len() == 1 {
                seen.iter()
                    .next()
                    .copied()
                    .unwrap_or(ScriptableColumnKind::String)
            } else {
                ScriptableColumnKind::String
            };
            ScriptableColumn {
                editable: matches!(
                    kind,
                    ScriptableColumnKind::String
                        | ScriptableColumnKind::Number
                        | ScriptableColumnKind::Bool
                ),
                kind,
                name,
            }
        })
        .collect()
}

pub(super) fn detect_anomalies(rows: &mut [ScriptableRow], columns: &[ScriptableColumn]) {
    let kind_of_column: HashMap<&str, ScriptableColumnKind> =
        columns.iter().map(|c| (c.name.as_str(), c.kind)).collect();
    for key in ID_FIELDS {
        let mut seen: HashMap<String, usize> = HashMap::new();
        for row in rows.iter() {
            if let Some(value) = row.fields.get(key).filter(|v| !v.is_empty()) {
                *seen.entry(value.clone()).or_default() += 1;
            }
        }
        for row in rows.iter_mut() {
            match row.fields.get(key) {
                Some(value) if !value.is_empty() && seen.get(value).copied().unwrap_or(0) > 1 => {
                    row.anomalies.push(format!("duplicate_id:{key}={value}"));
                }
                Some(value)
                    if value.is_empty()
                        && kind_of_column.get(key) == Some(&ScriptableColumnKind::String) =>
                {
                    row.anomalies.push(format!("empty_key:{key}"));
                }
                _ => {}
            }
        }
    }
    if rows.len() < MIN_ROWS_FOR_OUTLIER {
        return;
    }
    for column in columns
        .iter()
        .filter(|c| c.kind == ScriptableColumnKind::Number)
    {
        let parsed: Vec<Option<f64>> = rows
            .iter()
            .map(|r| r.fields.get(&column.name)?.parse().ok())
            .collect();
        let mut values: Vec<f64> = parsed.iter().flatten().copied().collect();
        if values.len() < MIN_ROWS_FOR_OUTLIER {
            continue;
        }
        let limit = median_of(&mut values) * OUTLIER_FACTOR;
        for (row, value) in rows.iter_mut().zip(parsed) {
            if let Some(v) = value.filter(|v| limit > 0.0 && *v > limit) {
                row.anomalies.push(format!("outlier:{}={v}", column.name));
            }
        }
    }
}
