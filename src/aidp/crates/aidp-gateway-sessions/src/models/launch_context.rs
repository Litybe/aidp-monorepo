use aidp_agents::{AgentImage, RouteRequest};

use crate::models::SessionRecord;
use crate::projects::Project;

/// What the request of a launch resolves to before a provider is chosen.
pub struct LaunchContext {
    /// The stored session a relaunch resumes.
    pub resuming: Option<SessionRecord>,
    pub project: Project,
    pub engine: String,
    pub images: Vec<AgentImage>,
    pub route_request: RouteRequest,
}
