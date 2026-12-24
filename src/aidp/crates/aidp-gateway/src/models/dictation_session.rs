use serde::Serialize;

/// Answer of `POST /api/dictation/session`: what a front needs to stream its microphone to Gemini.
#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct DictationSession {
    /// Single-use token of one live session; the API key stays in the daemon.
    pub token: String,
    /// Terms the recognizer should expect.
    pub vocabulary: Vec<String>,
}
