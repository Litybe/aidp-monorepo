use serde::Serialize;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AcpFsCapabilities {
    pub read_text_file: bool,
    pub write_text_file: bool,
}
