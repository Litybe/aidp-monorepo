use super::tool_listing::ToolListing;
use serde::Serialize;

#[derive(Serialize)]
pub struct ToolsList {
    pub tools: Vec<ToolListing>,
}
