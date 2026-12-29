use super::hub_tool_listing::HubToolListing;
use serde::Serialize;

#[derive(Serialize)]
pub struct HubToolsList {
    pub tools: Vec<HubToolListing>,
}
