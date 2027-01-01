//! Names, limits and field table of the settings routes.

use crate::models::enums::FieldKind;
use crate::models::setting_field::SettingField;
use aidp_core::models::enums::model_tier::ModelTier;
use aidp_tickets::models::enums::unknown_policy::UnknownPolicy;

/// First path segment of the routes.
pub const SETTINGS_SEGMENT: &str = "settings";
/// Dispatcher configuration file.
pub const CONFIG_FILE: &str = aidp_util::names::CONFIG_YAML_FILE;
/// Routing file.
pub const ROUTING_FILE: &str = aidp_util::names::ROUTING_FILE;
/// Event published after a settings file changed.
pub const EVENT_SETTINGS_CHANGED: &str = "settings.changed";
/// Key of the changed section in the event.
pub const EVENT_SECTION_KEY: &str = "section";

pub const KEY_MODELS: &str = "models";
pub const KEY_SYSTEM: &str = "system";
/// Reply key: the range of every numeric setting, shaped like `system`.
pub const KEY_LIMITS: &str = "limits";
pub const KEY_MIN: &str = "min";
pub const KEY_MAX: &str = "max";
pub const MESSAGE_ABOVE_MAX: &str = "must be at most";
pub const MESSAGE_BELOW_MIN: &str = "must be at least";
pub const MESSAGE_NOT_WHOLE: &str = "must be a whole number";
pub const MESSAGE_OVERLAP: &str = "must be smaller than markdown_max_chars";
/// Reply key: settings keys of `config.yaml` that no setting has.
pub const KEY_UNKNOWN: &str = "unknown";
/// Reply key: the `system` values as written in `config.yaml`, before the accessors clamp them.
pub const KEY_STORED: &str = "stored";
/// Section and fields of the chunk size and its overlap.
pub const SECTION_MEMORY: &str = "memory";
pub const MEMORY_CHUNK_FIELD: &str = "markdown_max_chars";
pub const MEMORY_OVERLAP_FIELD: &str = "markdown_overlap_chars";
/// Sections of a `system` body, each a top-level key of `config.yaml`.
pub const SYSTEM_SECTIONS: [&str; 7] = [
    "programs",
    "network",
    "gateway",
    "agents",
    "doctor_tuning",
    "memory",
    "caches",
];
/// Section of a `system` update that the daemon reads only at start; `agents.embedding_model` needs a restart too.
pub const SYSTEM_RESTART_SECTION: &str = "network";
/// Section of a `system` update that only `config.yaml` can change.
pub const SYSTEM_READ_ONLY_SECTION: &str = "programs";
pub const MESSAGE_READ_ONLY: &str = "read-only over HTTP: edit config.yaml";
pub const MESSAGE_NEGATIVE: &str = "must be a number >= 0";
pub const MESSAGE_RATIO: &str = "must be between 0 and 1";
pub const MESSAGE_MODEL_NAME: &str =
    "must be a non-empty name without spaces, control characters or a leading -";
pub const MESSAGE_FOLDER_NAME: &str = "must be a plain folder name: no / \\ : and not . or ..";
/// Model-name fields of the `agents` section.
pub const AGENT_MODEL_FIELDS: [&str; 2] = ["pr_fix_model", "distill_model"];
pub const AGENT_EMBEDDING_FIELD: &str = "embedding_model";
pub const SECTION_AGENTS: &str = "agents";
/// Ratio fields of a `system` update, as paths.
pub const SYSTEM_RATIO_PATHS: [&str; 3] = [
    "doctor_tuning.min_confidence",
    "memory.mmr_lambda",
    "memory.dedup_similarity",
];
pub const KEY_DEFAULTS: &str = "defaults";
pub const KEY_RULES: &str = "rules";
pub const KEY_REPOS: &str = "repos";
pub const KEY_MATCH: &str = "match";
pub const KEY_SERVICE: &str = "service";
pub const KEY_ROUTE: &str = "route";
pub const KEY_TRACK: &str = "track";
pub const KEY_TEMPLATE: &str = "template";
pub const KEY_FLOW: &str = "flow";
pub const KEY_TEST_FLOW: &str = "test_flow";

/// Sections of `routing.yaml` a `PUT` may carry.
pub const ROUTING_SECTIONS: [&str; 3] = [KEY_DEFAULTS, KEY_RULES, KEY_REPOS];
/// Keys of a `defaults` object.
pub const DEFAULTS_KEYS: [&str; 1] = [KEY_TRACK];
/// Keys of a `repos` entry.
pub const REPO_KEYS: [&str; 5] = [KEY_TEMPLATE, KEY_TRACK, KEY_FLOW, KEY_ROUTE, KEY_TEST_FLOW];
/// Criteria of a rule that hold one text.
pub const CRITERIA_TEXT_KEYS: [&str; 6] = [
    "component",
    "label",
    "epic",
    "key_prefix",
    "summary_regex",
    "issuetype",
];
/// Criteria of a rule that hold a list of texts.
pub const CRITERIA_LIST_KEYS: [&str; 2] = ["labels", "keywords"];
/// Key of the regular expression criterion.
pub const CRITERIA_REGEX_KEY: &str = "summary_regex";

/// Stage ids a model policy usually names.
pub const MODEL_STAGES: [&str; 16] = [
    "prepare",
    "plan",
    "implement",
    "repro",
    "review",
    "verdict",
    "fix",
    "test",
    "report",
    "brief",
    "generate",
    "animate",
    "import",
    "graph",
    "rooms",
    "write",
];
/// Model tiers a policy may use.
pub const MODEL_TIERS: [&str; 4] = [
    ModelTier::Low.as_str(),
    ModelTier::Medium.as_str(),
    ModelTier::High.as_str(),
    ModelTier::Fabulous.as_str(),
];

/// Most dispatcher slots a settings update accepts.
pub const MAX_SLOTS: u64 = 32;
/// Longest window, in minutes, after a reset that still counts as "just after".
pub const MAX_HEAVY_WINDOW_MINUTES: u64 = 300;
/// Highest percentage of `stop_at_7d_percent`.
pub const MAX_PERCENT: f64 = 100.0;

/// Every leaf `PUT /api/settings/budget` may set.
pub const BUDGET_FIELDS: &[SettingField] = &[
    SettingField {
        path: &["budget", "max_utilization_5h"],
        kind: FieldKind::Fraction,
    },
    SettingField {
        path: &["budget", "max_utilization_7d"],
        kind: FieldKind::Fraction,
    },
    SettingField {
        path: &["budget", "reserve_per_run_5h"],
        kind: FieldKind::UnitInterval,
    },
    SettingField {
        path: &["budget", "reserve_per_run_7d"],
        kind: FieldKind::UnitInterval,
    },
    SettingField {
        path: &["budget", "unknown_policy"],
        kind: FieldKind::Choice(UnknownPolicy::LABELS),
    },
    SettingField {
        path: &["budget", "learn"],
        kind: FieldKind::Bool,
    },
    SettingField {
        path: &["budget", "per_ticket", "code"],
        kind: FieldKind::Tokens,
    },
    SettingField {
        path: &["budget", "per_ticket", "art"],
        kind: FieldKind::Tokens,
    },
    SettingField {
        path: &["budget", "per_ticket", "map"],
        kind: FieldKind::Tokens,
    },
    SettingField {
        path: &["budget", "per_ticket", "doc"],
        kind: FieldKind::Tokens,
    },
    SettingField {
        path: &["budget", "per_ticket", "audio"],
        kind: FieldKind::Tokens,
    },
    SettingField {
        path: &["budget", "per_ticket", "default"],
        kind: FieldKind::Tokens,
    },
    SettingField {
        path: &["budget", "pixellab", "min_reserve"],
        kind: FieldKind::NonNegative,
    },
    SettingField {
        path: &["budget", "pixellab", "per_ticket"],
        kind: FieldKind::Count(0, u32::MAX as u64),
    },
    SettingField {
        path: &["dispatcher", "slots"],
        kind: FieldKind::Count(1, MAX_SLOTS),
    },
    SettingField {
        path: &["dispatcher", "test_slots"],
        kind: FieldKind::Count(1, MAX_SLOTS),
    },
    SettingField {
        path: &["dispatcher", "bug_slots"],
        kind: FieldKind::Count(1, MAX_SLOTS),
    },
    SettingField {
        path: &["dispatcher", "stop_at_7d_percent"],
        kind: FieldKind::OptionalPercent,
    },
    SettingField {
        path: &["dispatcher", "night", "enabled"],
        kind: FieldKind::Bool,
    },
    SettingField {
        path: &["dispatcher", "night", "start"],
        kind: FieldKind::ClockTime,
    },
    SettingField {
        path: &["dispatcher", "night", "end"],
        kind: FieldKind::ClockTime,
    },
    SettingField {
        path: &["dispatcher", "night", "heavy_after_reset"],
        kind: FieldKind::Bool,
    },
    SettingField {
        path: &["dispatcher", "night", "heavy_window_minutes"],
        kind: FieldKind::Count(1, MAX_HEAVY_WINDOW_MINUTES),
    },
];

/// Reply key: the change needs a daemon restart to apply.
pub const KEY_RELOAD_REQUIRED: &str = "reloadRequired";
/// Reply key: the file was rewritten.
pub const KEY_CHANGED: &str = "changed";
/// Tracks a routing entry may use.
pub const TRACK_NAMES: &str = "quick, standard, deep, bug";
