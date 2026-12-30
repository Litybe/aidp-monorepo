/// Token usage and estimated cost of one Hermes sub-agent session row.
#[derive(Debug, Clone, PartialEq)]
pub struct HermesSubagentUsage {
    pub id: String,
    pub model: Option<String>,
    pub started_at_ms: Option<u64>,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cache_read_tokens: u64,
    pub cache_write_tokens: u64,
    pub cost_usd: f64,
}
