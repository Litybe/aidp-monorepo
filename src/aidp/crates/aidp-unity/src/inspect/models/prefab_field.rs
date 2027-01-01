use crate::inspect::kinds::PrefabFieldKind;
use serde::Serialize;
use serde_json::Value as Json;

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PrefabField {
    pub name: String,
    pub kind: PrefabFieldKind,
    #[cfg_attr(
        feature = "ts",
        ts(type = "number | boolean | string | { x?: number; y?: number; z?: number }")
    )]
    pub value: Json,
}
