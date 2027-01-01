use serde::Serialize;
use serde_json::Value;

/// The body of `GET /api/pixellab/balance`; the snapshot fields are `null` until one is recorded.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PixellabBalanceReport {
    pub balance: Option<f64>,
    pub below_reserve: bool,
    pub min_reserve: f64,
    pub raw: Option<Value>,
    pub recorded_at: Option<String>,
    pub run_id: Option<String>,
}

#[cfg(test)]
#[path = "../../tests/unit/pixellab_balance_report_tests.rs"]
mod tests;
