use super::github_snapshot::GithubSnapshot;
use super::lenient::lenient;
use aidp_tickets::model::Source;
use aidp_tickets::models::track::Track;
use serde::Deserialize;
use serde_json::Value;

/// The fields a flow reads from the ticket it delivers, each one optional.
#[derive(Deserialize, Default, Debug, Clone, PartialEq)]
pub struct TicketSnapshot {
    #[serde(default, deserialize_with = "lenient")]
    pub key: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    pub summary: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    pub description: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    pub source: Option<Source>,
    #[serde(default, deserialize_with = "lenient")]
    pub track: Option<Track>,
    #[serde(default, deserialize_with = "lenient")]
    pub github: Option<GithubSnapshot>,
}

impl TicketSnapshot {
    /// The snapshot of `ticket`; empty when it is not an object.
    pub fn of(ticket: &Value) -> Self {
        Self::deserialize(ticket).unwrap_or_default()
    }
}
