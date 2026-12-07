use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct AcpErrorBody {
    pub code: i64,
    pub message: String,
}
