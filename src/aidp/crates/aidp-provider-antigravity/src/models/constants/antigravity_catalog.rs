//! Antigravity slugs fuse a model and its effort (`gemini-helium-high`): the efforts, the built-in models, the joint.

pub const AGY_EFFORTS: [&str; 4] = ["low", "medium", "high", "xhigh"];
pub const BUILT_IN_EFFORTS: [&str; 3] = ["low", "medium", "high"];
pub const DEFAULT_EFFORT: &str = "medium";
pub const BUILT_IN_MODELS: [&str; 3] = ["gemini-helium", "gemini-4-neon", "gemini-4-carbon"];
pub const EFFORT_SEPARATOR: char = '-';
pub const LIST_MODELS_ARG: &str = "models";
pub const LIST_MODELS_FAILED: &str = "the Antigravity CLI did not return its model list";
pub const SLUG_LABEL_SEPARATOR: char = '\t';
pub const LABEL_EFFORT_OPEN: &str = " (";
pub const LABEL_EFFORT_CLOSE: char = ')';
