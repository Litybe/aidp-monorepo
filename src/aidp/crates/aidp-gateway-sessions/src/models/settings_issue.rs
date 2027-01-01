use serde::Serialize;

/// One refused value of a settings change, by its dotted key.
#[derive(Serialize)]
pub struct SettingsIssue {
    pub key: String,
    pub message: String,
}
