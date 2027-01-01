use crate::inspect::kinds::ScriptableColumnKind;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ScriptableColumn {
    pub name: String,
    pub kind: ScriptableColumnKind,
    pub editable: bool,
}
