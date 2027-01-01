use aidp_gateway_base::bus::Bus;
use aidp_gateway_base::shutdown::Shutdown;
use aidp_gateway_runs::model_service::ModelService;
use aidp_gateway_sessions::projects::Projects;
use aidp_gateway_sessions::sessions::SessionManager;
use std::sync::Arc;

/// What the daemon's engines are built over.
pub(crate) struct EngineSeeds<'a> {
    pub(crate) sessions: &'a Arc<SessionManager>,
    pub(crate) projects: &'a Arc<Projects>,
    pub(crate) bus: &'a Arc<Bus>,
    pub(crate) model: &'a Arc<ModelService>,
    pub(crate) shutdown: &'a Arc<Shutdown>,
}
