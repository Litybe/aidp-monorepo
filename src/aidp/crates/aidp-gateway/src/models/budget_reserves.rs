use serde::Serialize;

/// The budget share kept free in each window, and whether it is learned.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BudgetReserves {
    pub five_hour: f64,
    pub seven_day: f64,
    pub learned: bool,
}
