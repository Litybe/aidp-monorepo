/// One row of the Hermes `sessions` table: the model, its billing and what it consumed.
#[derive(Debug, Clone, PartialEq)]
pub struct HermesSessionCostRow {
    pub model: String,
    pub billing_provider: String,
    pub input: u64,
    pub output: u64,
    pub cache_read: u64,
    pub cache_write: u64,
    pub estimated_cost_usd: f64,
}
