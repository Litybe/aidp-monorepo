/// One rate-limit window: the share used and when it resets (epoch seconds).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct QuotaWindow {
    pub utilization: f64,
    pub resets_at: i64,
}
