//! Constants of the dispatcher pause write.

use crate::models::enums::OriginKind;

/// Actor recorded when a pause change carries none.
pub const DEFAULT_PAUSE_ACTOR: &str = OriginKind::Api.as_str();
