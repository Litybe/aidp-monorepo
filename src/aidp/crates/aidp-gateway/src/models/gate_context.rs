use crate::models::origin_check::OriginCheck;
use tiny_http::Method;

/// What the auth and read-only decision reads of a request and of the daemon.
pub(crate) struct GateContext<'a> {
    pub(crate) origin: OriginCheck<'a>,
    pub(crate) is_loopback: bool,
    pub(crate) ui_token: &'a str,
    pub(crate) given: &'a str,
    pub(crate) read_only: bool,
    pub(crate) method: &'a Method,
    pub(crate) segs: &'a [&'a str],
}
