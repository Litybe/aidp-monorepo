use serde::Serialize;

/// The `{error, code}` body of a failed request.
#[derive(Serialize)]
pub struct ErrorBody {
    pub error: String,
    pub code: &'static str,
}
