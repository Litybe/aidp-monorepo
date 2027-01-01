use serde::Deserialize;

use super::enums::acp_permission_kind::AcpPermissionKind;

/// One option of a permission request.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AcpPermissionOption {
    #[serde(default, deserialize_with = "crate::lenient::field")]
    pub option_id: Option<String>,
    #[serde(default, deserialize_with = "crate::lenient::field")]
    pub name: Option<String>,
    #[serde(default, deserialize_with = "crate::lenient::field")]
    pub kind: Option<AcpPermissionKind>,
}
