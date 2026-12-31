use super::*;
use crate::mcp_upstream::McpUpstream;
use aidp_agents::{McpServerConfig, McpTransport};
use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::rc::Rc;
use std::time::Duration;

const SERVER: &str = "art";
const TOOL: &str = "health";
const TOOLS_REPLY: &str = r#"{"tools":[{"name":"health","description":"Server state"}]}"#;
const CALL_REPLY: &str = r#"{"content":[{"type":"image","data":"AA==","mimeType":"image/png"}]}"#;

struct FakeUpstream;

impl McpUpstream for FakeUpstream {
    fn request(
        &mut self,
        method: &str,
        _params: Value,
        _limit: Duration,
    ) -> Result<Value, McpUpstreamError> {
        let reply = match method {
            METHOD_TOOLS_LIST => TOOLS_REPLY,
            METHOD_TOOLS_CALL => CALL_REPLY,
            _ => "{}",
        };
        Ok(serde_json::from_str(reply).expect("fixture"))
    }

    fn notify(&mut self, _method: &str) -> Result<(), McpUpstreamError> {
        Ok(())
    }
}

#[derive(Default)]
struct FakeConnector {
    started: Cell<usize>,
}

impl McpConnector for FakeConnector {
    fn connect(&self, _config: &McpServerConfig) -> Result<Box<dyn McpUpstream>, McpUpstreamError> {
        self.started.set(self.started.get() + 1);
        Ok(Box::new(FakeUpstream))
    }
}

fn definitions() -> BTreeMap<String, McpHubDefinition> {
    let config = McpServerConfig {
        name: SERVER.to_string(),
        transport: McpTransport::Stdio,
        url: None,
        headers: BTreeMap::new(),
        command: Some("node".to_string()),
        args: Vec::new(),
        env: BTreeMap::new(),
    };
    BTreeMap::from([(
        SERVER.to_string(),
        McpHubDefinition {
            config,
            problem: None,
        },
    )])
}

#[test]
fn an_inactive_server_is_refused_and_never_started() {
    let connector = FakeConnector::default();
    let session = FakeSession::default();
    let mut hub = McpHub::new(definitions(), &session, &connector);

    let refused = hub.call(SERVER, TOOL, Value::Null).expect_err("inactive");
    let listed = hub.search(Some(TOOL), None).expect("search");

    assert_eq!(refused, format!("{INACTIVE_SERVER}: {SERVER}"));
    assert_eq!(listed[0].state, McpHubState::Inactive);
    assert!(listed[0].tools.is_none());
    assert_eq!(connector.started.get(), 0);
}

#[test]
fn an_enabled_server_starts_once_and_relays_content_as_is() {
    let connector = FakeConnector::default();
    let session = FakeSession::default();
    let mut hub = McpHub::new(definitions(), &session, &connector);
    assert_eq!(
        hub.enable(SERVER).expect("enable").state,
        McpHubState::Active
    );

    let found = hub.search(Some("state"), None).expect("search");
    let reply = hub.call(SERVER, TOOL, Value::Null).expect("call");

    assert_eq!(found[0].tools.as_ref().expect("tools")[0].name, TOOL);
    assert_eq!(
        reply,
        serde_json::from_str::<Value>(CALL_REPLY).expect("fixture")
    );
    assert_eq!(connector.started.get(), 1);
}

#[derive(Default)]
struct FakeSession {
    active: RefCell<BTreeSet<String>>,
}

impl McpHubSession for FakeSession {
    fn grants(&self) -> Result<McpHubGrants, String> {
        Ok(McpHubGrants {
            active: self.active.borrow().clone(),
            ..McpHubGrants::default()
        })
    }

    fn enable(&self, server: &str) -> Result<(), String> {
        self.active.borrow_mut().insert(server.to_string());
        Ok(())
    }
}

struct LaneSession;

impl McpHubSession for LaneSession {
    fn grants(&self) -> Result<McpHubGrants, String> {
        Ok(McpHubGrants {
            active: [SERVER.to_string()].into(),
            denied_tools: BTreeMap::from([(SERVER.to_string(), vec![TOOL.to_string()])]),
            ..McpHubGrants::default()
        })
    }

    fn enable(&self, _server: &str) -> Result<(), String> {
        Ok(())
    }
}

#[test]
fn a_forbidden_tool_is_neither_listed_nor_called() {
    let connector = FakeConnector::default();
    let mut hub = McpHub::new(definitions(), &LaneSession, &connector);

    let listed = hub.search(None, Some(SERVER)).expect("search");
    let refused = hub.call(SERVER, TOOL, Value::Null).expect_err("denied");

    assert!(listed[0].tools.as_ref().expect("tools").is_empty());
    assert_eq!(refused, format!("{DENIED_TOOL}: {SERVER}/{TOOL}"));
}

struct PagedUpstream {
    reply: Value,
    listed: Rc<Cell<usize>>,
}

impl McpUpstream for PagedUpstream {
    fn request(
        &mut self,
        method: &str,
        _params: Value,
        _limit: Duration,
    ) -> Result<Value, McpUpstreamError> {
        if method == METHOD_TOOLS_LIST {
            self.listed.set(self.listed.get() + 1);
        }
        Ok(self.reply.clone())
    }

    fn notify(&mut self, _method: &str) -> Result<(), McpUpstreamError> {
        Ok(())
    }
}

struct PagedConnector {
    reply: Value,
    listed: Rc<Cell<usize>>,
}

impl McpConnector for PagedConnector {
    fn connect(&self, _config: &McpServerConfig) -> Result<Box<dyn McpUpstream>, McpUpstreamError> {
        Ok(Box::new(PagedUpstream {
            reply: self.reply.clone(),
            listed: Rc::clone(&self.listed),
        }))
    }
}

fn paged(tools: usize, next_cursor: Option<&str>) -> PagedConnector {
    let tools: Vec<McpHubTool> = (0..tools)
        .map(|index| McpHubTool {
            name: format!("{TOOL}_{index}"),
            description: None,
            input_schema: None,
        })
        .collect();
    let mut reply = BTreeMap::from([("tools", serde_json::to_value(tools).expect("tools"))]);
    if let Some(cursor) = next_cursor {
        reply.insert("nextCursor", Value::from(cursor));
    }
    PagedConnector {
        reply: serde_json::to_value(reply).expect("reply"),
        listed: Rc::default(),
    }
}

#[test]
fn a_repeated_cursor_ends_the_listing() {
    let connector = paged(1, Some("again"));
    let mut hub = McpHub::new(definitions(), &LaneSession, &connector);

    hub.search(None, Some(SERVER)).expect("search");

    assert_eq!(connector.listed.get(), 2);
}

#[test]
fn a_truncated_search_says_how_many_tools_it_left_out() {
    let connector = paged(MAX_SCHEMAS + 3, None);
    let mut hub = McpHub::new(definitions(), &LaneSession, &connector);

    let found = hub.search(Some(TOOL), None).expect("search");

    assert_eq!(found[0].tools.as_ref().expect("tools").len(), MAX_SCHEMAS);
    assert_eq!(found[0].omitted_tools, Some(3));
}

struct DisabledSession;

impl McpHubSession for DisabledSession {
    fn grants(&self) -> Result<McpHubGrants, String> {
        Ok(McpHubGrants {
            hub_disabled: true,
            ..McpHubGrants::default()
        })
    }

    fn enable(&self, _server: &str) -> Result<(), String> {
        Ok(())
    }
}

#[test]
fn a_disabled_hub_refuses_every_tool() {
    let connector = FakeConnector::default();
    let mut hub = McpHub::new(definitions(), &DisabledSession, &connector);
    let refusal = Some(HUB_DISABLED.to_string());

    assert_eq!(hub.search(None, None).err(), refusal);
    assert_eq!(hub.enable(SERVER).err(), refusal);
    assert_eq!(hub.call(SERVER, TOOL, Value::Null).err(), refusal);
}
