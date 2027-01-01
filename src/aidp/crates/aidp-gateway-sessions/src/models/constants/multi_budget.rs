//! Constants for multi-provider budget evaluation.

/// Safe upper bound for `max_launches` on providers without rolling subscription limits.
pub const UNCONSTRAINED_MAX_LAUNCHES: usize = 64;
/// French label for the five-hour window.
pub const WINDOW_FIVE_HOUR_LABEL_FR: &str = "5 h";
/// French label for the seven-day window.
pub const WINDOW_SEVEN_DAY_LABEL_FR: &str = "7 j";
/// French explanation when a provider is cooling down after a quota failure.
pub const WHY_COOLDOWN_FR: &str = "cooldown actif";
/// French explanation when no provider is configured in the routing chain.
pub const WHY_NO_PROVIDER_FR: &str = "aucun fournisseur dans la chaîne de routage";
