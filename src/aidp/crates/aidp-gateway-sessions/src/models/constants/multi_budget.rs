//! Constants for multi-provider budget evaluation and wire verdict labels.

/// Safe upper bound for `max_launches` on providers without rolling subscription limits.
pub const UNCONSTRAINED_MAX_LAUNCHES: usize = 64;
/// Wire verdict label when launches are allowed.
pub const VERDICT_ALLOW: &str = "allow";
/// Wire verdict label when quota is unknown and launches are throttled.
pub const VERDICT_CONSERVATIVE: &str = "conservative";
/// Wire verdict label when every provider in the chain must wait.
pub const VERDICT_WAIT: &str = "wait";
/// Wire verdict label when the budget guard pauses launches indefinitely.
pub const VERDICT_PAUSED: &str = "paused";
/// Wire key for the five-hour window.
pub const WINDOW_FIVE_HOUR_KEY: &str = "5h";
/// Wire key for the seven-day window.
pub const WINDOW_SEVEN_DAY_KEY: &str = "7d";
/// French label for the five-hour window.
pub const WINDOW_FIVE_HOUR_LABEL_FR: &str = "5 h";
/// French label for the seven-day window.
pub const WINDOW_SEVEN_DAY_LABEL_FR: &str = "7 j";
/// French explanation when a provider is cooling down after a quota failure.
pub const WHY_COOLDOWN_FR: &str = "cooldown actif";
/// French explanation when no provider is configured in the routing chain.
pub const WHY_NO_PROVIDER_FR: &str = "aucun fournisseur dans la chaîne de routage";
/// Milliseconds in one second.
pub const MILLIS_PER_SECOND: i64 = 1000;
/// Origin kind identifying sessions launched by the dispatcher.
pub const DISPATCHER_ORIGIN_KIND: &str = "dispatcher";
