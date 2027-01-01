//! Live Unity test progress of the CI: the flow route and the watcher that announces writes.

use crate::app_state::App;
use crate::models::ci_tests_changed_event::CiTestsChangedEvent;
use crate::models::constants::ci_tests::*;
use aidp_gateway_base::bus::Bus;
use aidp_gateway_base::models::constants::http_api::FLOWS_SEGMENT;
use aidp_gateway_base::models::constants::http_status::STATUS_OK;
use aidp_integrations::branch_key::ticket_key_from_branch;
use aidp_unity::ci_runs::{default_root, latest_report, progress_sizes, read_info};
use serde_json::Value;
use std::sync::Arc;
use std::thread;
use tiny_http::Method;

/// Answers `GET /api/flows/:key/ci-tests`: the report, or `null` without flow or run.
pub fn handle(app: &App, method: &Method, path: &str) -> Option<(u16, Value)> {
    if *method != Method::Get {
        return None;
    }
    let segments =
        aidp_gateway_base::path_segments::split(aidp_gateway_base::path_segments::route_path(path));
    let segments: Vec<&str> = segments.iter().map(String::as_str).collect();
    let [FLOWS_SEGMENT, key, "ci-tests"] = segments.as_slice() else {
        return None;
    };
    let engine = app.flows.as_ref()?;
    let entry = engine.index_entry(key);
    let report = entry.zip(default_root()).and_then(|(entry, root)| {
        latest_report(
            &root,
            &entry.repo,
            |branch| {
                ticket_key_from_branch(branch).is_some_and(|found| found.eq_ignore_ascii_case(key))
            },
            aidp_gateway_base::time::now_ms(),
        )
    });
    Some((STATUS_OK, serde_json::to_value(report).unwrap_or_default()))
}

/// Emits `ci.tests_changed` for each run whose progress files grew.
pub fn spawn_watcher(bus: Arc<Bus>) {
    let Some(root) = default_root() else {
        return;
    };
    let spawned = thread::Builder::new()
        .name(WATCHER_THREAD.to_string())
        .spawn(move || {
            let mut known = progress_sizes(&root);
            loop {
                thread::sleep(WATCH_INTERVAL);
                let sizes = progress_sizes(&root);
                for (dir, size) in &sizes {
                    if known.get(dir) == Some(size) {
                        continue;
                    }
                    let Some(info) = read_info(dir) else {
                        continue;
                    };
                    let event = CiTestsChangedEvent {
                        key: ticket_key_from_branch(&info.branch),
                        run_id: info.run_id,
                        branch: info.branch,
                    };
                    if let Ok(payload) = serde_json::to_value(event) {
                        bus.emit("ci.tests_changed", payload);
                    }
                }
                known = sizes;
            }
        });
    if let Err(error) = spawned {
        tracing::warn!(%error, "CI test watcher not started");
    }
}
