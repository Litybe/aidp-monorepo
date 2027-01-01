//! The hub's switches on the daemon: those of its session, else the defaults plus its own.

use aidp_agents::models::constants::mcp::HUB_SERVER_NAME as HUB_SERVER;
use aidp_daemon_client::bearer;
use aidp_gateway::mcp_hub_session::McpHubSession;
use aidp_gateway::models::mcp_hub_enable_input::McpHubEnableInput;
use aidp_gateway::models::mcp_hub_grants::McpHubGrants;
use aidp_gateway::models::mcp_hub_view::McpHubView;
use aidp_gateway_base::routes::SESSIONS;
use aidp_util::http::{APPLICATION_JSON, AUTHORIZATION, CONTENT_TYPE};
use aidp_util::url::encode_segment;
use std::cell::RefCell;
use std::collections::BTreeSet;

use crate::models::constants::mcp_hub::{
    DAEMON_ERROR_CHARS, DAEMON_TIMEOUT, DAEMON_UNAVAILABLE, DEFAULTS_PATH, SESSION_MCP_PATH,
};

pub struct DaemonHubSession {
    pub base_url: String,
    pub token: Option<String>,
    /// `None` outside AIDP.
    pub session: Option<String>,
    /// What `mcp_enable` switched on without a session; the daemon defaults stay untouched.
    pub enabled: RefCell<BTreeSet<String>>,
}

impl DaemonHubSession {
    fn url(&self) -> String {
        match &self.session {
            Some(session) => format!(
                "{}{SESSIONS}/{}{SESSION_MCP_PATH}",
                self.base_url,
                encode_segment(session)
            ),
            None => format!("{}{DEFAULTS_PATH}", self.base_url),
        }
    }

    fn request(&self, method: &str) -> ureq::Request {
        let url = self.url();
        let request = ureq::AgentBuilder::new()
            .timeout(DAEMON_TIMEOUT)
            .build()
            .request(method, &url);
        match self.token.as_deref().and_then(bearer) {
            Some(value) => request.set(AUTHORIZATION, &value),
            None => request,
        }
    }
}

impl DaemonHubSession {
    fn granted(&self, view: McpHubView) -> McpHubGrants {
        let hub_disabled = view
            .servers
            .iter()
            .any(|server| server.name == HUB_SERVER && !server.active);
        let mut active = self.enabled.borrow().clone();
        active.extend(
            view.servers
                .into_iter()
                .filter(|server| server.active)
                .map(|server| server.name),
        );
        McpHubGrants {
            active,
            denied_tools: view.denied_tools,
            hub_disabled,
        }
    }
}

fn failure(error: ureq::Error) -> String {
    match error {
        ureq::Error::Status(code, response) => format!(
            "{DAEMON_UNAVAILABLE}: {code} {}",
            aidp_util::text::head(
                &response.into_string().unwrap_or_default(),
                DAEMON_ERROR_CHARS
            )
        ),
        transport => format!("{DAEMON_UNAVAILABLE}: {transport}"),
    }
}

impl McpHubSession for DaemonHubSession {
    fn grants(&self) -> Result<McpHubGrants, String> {
        let response = self.request("GET").call().map_err(failure)?;
        let view: McpHubView = serde_json::from_reader(response.into_reader())
            .map_err(|error| format!("{DAEMON_UNAVAILABLE}: {error}"))?;
        Ok(self.granted(view))
    }

    fn enable(&self, server: &str) -> Result<(), String> {
        if self.session.is_none() {
            self.enabled.borrow_mut().insert(server.to_string());
            return Ok(());
        }
        let body = serde_json::to_string(&McpHubEnableInput {
            server: server.to_string(),
        })
        .map_err(|error| error.to_string())?;
        self.request("POST")
            .set(CONTENT_TYPE, APPLICATION_JSON)
            .send_string(&body)
            .map(|_| ())
            .map_err(failure)
    }
}

#[cfg(test)]
#[path = "../../tests/unit/mcp_hub_daemon_tests.rs"]
mod tests;
