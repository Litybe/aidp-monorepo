/// Append-only log of the routing decisions and their outcomes, in the gateway state dir.
pub const DECISIONS_FILE: &str = "routing-decisions.jsonl";
/// Size the decision log is trimmed to, oldest lines first, whatever the retention.
pub const MAX_DECISIONS_BYTES: usize = 8 * 1024 * 1024;
/// Cooldown ends by provider, in the gateway state dir.
pub const COOLDOWNS_FILE: &str = "provider-cooldowns.json";
/// Bus event published when the matrix chose a provider.
pub const EVENT_ROUTING_DECIDED: &str = "routing.decided";
pub const WINDOW_FIVE_HOUR: &str = "five_hour";
pub const WINDOW_SEVEN_DAY: &str = "seven_day";
