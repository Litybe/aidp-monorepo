/// A subscription rate-limit window as last observed.
#[derive(Debug, Clone, PartialEq)]
pub struct RateWindowSignal {
    pub name: String,
    pub utilization: f64,
    pub resets_at_ms: i64,
}
