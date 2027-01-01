//! Constants of the dispatcher pause write.

use aidp_gateway_base::models::enums::origin_kind::OriginKind;

/// Actor recorded when a pause change carries none.
pub const DEFAULT_PAUSE_ACTOR: &str = OriginKind::Api.as_str();
