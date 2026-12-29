use super::*;

const BASE_URL: &str = "http://daemon.test";
const HOSTILE_SESSION: &str = "a/b?c#d";
const REFUSAL_STATUS: u16 = 409;

#[test]
fn the_session_id_stays_one_url_segment() {
    let session = DaemonHubSession {
        base_url: BASE_URL.to_string(),
        token: None,
        session: HOSTILE_SESSION.to_string(),
    };

    assert_eq!(
        session.url(),
        format!("{BASE_URL}{SESSIONS_PATH}/a%2Fb%3Fc%23d{SESSION_MCP_PATH}")
    );
}

#[test]
fn a_long_refusal_of_the_daemon_is_cut() {
    let body = "x".repeat(DAEMON_ERROR_CHARS * 3);
    let response = ureq::Response::new(REFUSAL_STATUS, "Conflict", &body).expect("response");

    let message = failure(ureq::Error::Status(REFUSAL_STATUS, response));

    assert_eq!(
        message,
        format!(
            "{DAEMON_UNAVAILABLE}: {REFUSAL_STATUS} {}",
            &body[..DAEMON_ERROR_CHARS]
        )
    );
}
