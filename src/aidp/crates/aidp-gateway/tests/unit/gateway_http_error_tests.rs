use super::GatewayHttpError;
use aidp_core::models::enums::{ErrorKind, HasErrorKind};

fn kind_of(status: u16, code: &str) -> ErrorKind {
    GatewayHttpError {
        status,
        message: String::new(),
        code: code.to_string(),
    }
    .kind()
}

#[test]
fn kind_follows_the_status_and_the_shutting_down_code() {
    let cases = [
        (400, "bad_request", ErrorKind::Invalid),
        (403, "forbidden", ErrorKind::Unauthorized),
        (404, "not_found", ErrorKind::NotFound),
        (409, "conflict", ErrorKind::Conflict),
        (502, "upstream", ErrorKind::Upstream),
        (503, "config", ErrorKind::Config),
        (503, "shutting_down", ErrorKind::ShuttingDown),
        (500, "io", ErrorKind::Internal),
    ];
    for (status, code, expected) in cases {
        assert_eq!(kind_of(status, code), expected, "{status} {code}");
    }
}
