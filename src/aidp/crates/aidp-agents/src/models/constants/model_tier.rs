pub const LOW_ALIAS: &str = "haiku";
pub const MEDIUM_ALIAS: &str = "sonnet";
pub const HIGH_ALIAS: &str = "opus";
pub const FABULOUS_ALIAS: &str = "fable";

/// Tier name and the Claude alias it stands for; the alias is also the legacy tier name.
pub const TIER_ALIASES: [(&str, &str); 4] = [
    ("low", LOW_ALIAS),
    ("medium", MEDIUM_ALIAS),
    ("high", HIGH_ALIAS),
    ("fabulous", FABULOUS_ALIAS),
];
