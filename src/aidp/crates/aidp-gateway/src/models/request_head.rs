use tiny_http::Method;

/// The request line and the headers of a request, copied out before its body is read.
pub(crate) struct RequestHead {
    pub(crate) method: Method,
    pub(crate) path: String,
    pub(crate) query: String,
    pub(crate) auth: String,
    pub(crate) xtoken: String,
    pub(crate) origin: String,
    pub(crate) hub_sig: String,
    pub(crate) github_event: String,
    pub(crate) accept_encoding: String,
    pub(crate) host: String,
}
