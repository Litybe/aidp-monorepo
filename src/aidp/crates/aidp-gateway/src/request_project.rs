//! Which registered project a request is about.

use crate::app_state::App;
use aidp_gateway_base::models::api_error::ApiError;
use aidp_gateway_base::models::constants::http_status::STATUS_BAD_REQUEST;
use aidp_gateway_base::models::constants::http_status::STATUS_NOT_FOUND;
use aidp_gateway_sessions::projects::Project;
use serde_json::Value;

/// The project asked for (id or name), else the only registered one; several registered and none asked is a 400.
pub(crate) fn resolve_project(app: &App, requested: Option<&str>) -> Result<Project, (u16, Value)> {
    let mut all = app.projects.list();
    let names = || {
        let names: Vec<&str> = all.iter().map(|project| project.name.as_str()).collect();
        names.join(", ")
    };
    if let Some(name) = requested {
        return app.projects.get(name).ok_or_else(|| {
            ApiError::refused(
                STATUS_NOT_FOUND,
                format!("unknown project `{name}`; registered: {}", names()),
            )
        });
    }
    match all.len() {
        1 => Ok(all.remove(0)),
        0 => Err(ApiError::refused(STATUS_NOT_FOUND, "no project registered")),
        _ => Err(ApiError::refused(
            STATUS_BAD_REQUEST,
            format!(
                "several projects registered: pass `project` (one of: {})",
                names()
            ),
        )),
    }
}
