use super::*;
use aidp_agents::McpTransport;
use aidp_gateway::models::mcp_catalog_server::McpCatalogServer;

const BASE_URL: &str = "http://daemon.test";
const HOSTILE_SESSION: &str = "a/b?c#d";
const REFUSAL_STATUS: u16 = 409;
const SERVER: &str = "web";

fn view(hub_active: bool) -> McpHubView {
    let server = McpCatalogServer {
        name: HUB_SERVER.to_string(),
        transport: McpTransport::Stdio,
        active: hub_active,
        denied: false,
    };
    McpHubView {
        servers: vec![server],
        denied_tools: Default::default(),
        hub: false,
    }
}

#[test]
fn without_a_session_the_hub_reads_the_defaults_and_keeps_its_own_switches() {
    let session = DaemonHubSession {
        base_url: BASE_URL.to_string(),
        token: None,
        session: None,
        enabled: Default::default(),
    };

    session.enable(SERVER).expect("kept in memory");
    let grants = session.granted(view(true));

    assert_eq!(session.url(), format!("{BASE_URL}{DEFAULTS_PATH}"));
    assert!(grants.active.contains(SERVER));
    assert!(!grants.hub_disabled);
    assert!(session.granted(view(false)).hub_disabled);
}

#[test]
fn the_session_id_stays_one_url_segment() {
    let session = DaemonHubSession {
        base_url: BASE_URL.to_string(),
        token: None,
        session: Some(HOSTILE_SESSION.to_string()),
        enabled: Default::default(),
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
