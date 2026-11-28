use serde::Serialize;

use super::enums::ControlSubtype;

/// The `request` of an interrupt control request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct InterruptRequestBody {
    pub subtype: ControlSubtype,
}
