use serde::Serialize;

/// What `status` and `cancel` report.
#[derive(Serialize)]
pub(crate) struct TransitionReply<'a> {
    pub key: &'a str,
    pub from: &'static str,
    pub to: &'static str,
}
