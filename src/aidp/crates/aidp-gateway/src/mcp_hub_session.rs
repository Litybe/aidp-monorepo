//! Where the hub reads what its session may use: asked again at every call.

use crate::models::mcp_hub_grants::McpHubGrants;
use std::cell::RefCell;
use std::collections::BTreeSet;

pub trait McpHubSession {
    fn grants(&self) -> Result<McpHubGrants, String>;
    fn enable(&self, server: &str) -> Result<(), String>;
}

/// A hub without a daemon: the default server plus what it was started with, kept in memory.
pub struct LocalHubSession {
    active: RefCell<BTreeSet<String>>,
}

impl LocalHubSession {
    pub fn new(enabled: &[String]) -> Self {
        let mut active: BTreeSet<String> = enabled.iter().cloned().collect();
        active.insert(crate::models::constants::mcp_hub::DEFAULT_ACTIVE_SERVER.to_string());
        Self {
            active: RefCell::new(active),
        }
    }
}

impl McpHubSession for LocalHubSession {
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
