//! What a pipeline stage runs with when it pins no `model:` or `effort:`.

use crate::models::enums::{EffortLevel, ModelTier};

/// Tier of a stage that pins no `model:`: the lowest one.
pub const DEFAULT_STAGE_MODEL: ModelTier = ModelTier::Low;
/// Effort of a stage that pins no `effort:`.
pub const DEFAULT_STAGE_EFFORT: EffortLevel = EffortLevel::Low;
