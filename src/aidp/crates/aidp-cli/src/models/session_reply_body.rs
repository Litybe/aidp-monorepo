use serde::Serialize;

/// Body of a follow-up message to a session.
#[derive(Serialize)]
pub struct SessionReplyBody<'a> {
    pub text: &'a str,
}
