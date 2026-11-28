use serde::Serialize;

use super::enums::ControlSubtype;

/// The `request` of a control request line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ControlRequestBody {
    pub subtype: ControlSubtype,
}
