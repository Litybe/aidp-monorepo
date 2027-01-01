use serde::Serialize;

/// What `new`, `edit` and a single-ticket `route` report.
#[derive(Serialize)]
pub(crate) struct KeyReply<'a> {
    pub key: &'a str,
}
