/// How a turn ended: its final text, outcome label, cost and duration when reported.
#[derive(Debug, Clone, PartialEq)]
pub struct TurnReport {
    pub is_error: bool,
    pub text: String,
    pub outcome: Option<String>,
    pub cost_usd: Option<f64>,
    pub duration_ms: Option<u64>,
}
