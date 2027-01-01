//! What a new local ticket is made of.

use crate::model::{IssueType, Priority};
use crate::models::track::Track;

/// The fields of a local ticket to create; `None` takes the routed template or the default body.
#[derive(Clone, Debug)]
pub struct LocalTicket {
    pub service: String,
    pub summary: String,
    pub issue_type: IssueType,
    pub priority: Priority,
    pub labels: Vec<String>,
    pub template: Option<String>,
    pub track: Option<Track>,
    pub epic: Option<String>,
    pub body: Option<String>,
}
