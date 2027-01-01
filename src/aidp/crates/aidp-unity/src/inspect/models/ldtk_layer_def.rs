use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct LdtkLayerDef {
    pub identifier: String,
    #[serde(rename = "type")]
    pub kind: String,
}
