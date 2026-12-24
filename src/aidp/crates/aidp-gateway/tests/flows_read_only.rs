//! The read-only gate of the HTTP server over the flow routes.

use aidp_gateway::http::{serve_on, HttpConfig};
use aidp_testkit::TempWorkspace;
use serde_json::json;
use std::net::TcpListener;
use std::path::PathBuf;

const FLOWS_PATH: &str = "/api/flows";
const STATUS_FORBIDDEN: u16 = 403;

#[test]
fn it_read_only_mode_refuses_every_post_and_serves_gets() {
    let workspace = TempWorkspace::new("flows_api_read_only");
    let state_dir = workspace.path().to_path_buf();
    std::fs::write(state_dir.join(".defaults-seeded"), "").unwrap();
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let config = HttpConfig {
        state_dir,
        vault_root: PathBuf::new(),
        hook_token: "hook-secret".to_string(),
        ui_token: "ui-secret".to_string(),
        read_only: true,
        allowed_origins: vec![],
    };
    let handle = serve_on(listener, config).unwrap();
    let base = format!("http://127.0.0.1:{port}{FLOWS_PATH}");
    let posts = [
        base.clone(),
        format!("{base}/LOC-1/pause"),
        format!("{base}/LOC-1/resume"),
        format!("{base}/LOC-1/abort"),
        format!("{base}/LOC-1/manual"),
        format!("{base}/LOC-1/steps/approve/approve"),
        format!("{base}/LOC-1/steps/approve/verdict"),
    ];

    for url in &posts {
        let status = ureq::post(url)
            .send_json(json!({}))
            .unwrap_or_else(|e| e.into_response().unwrap())
            .status();
        assert_eq!(status, STATUS_FORBIDDEN, "{url}");
    }
    let read = ureq::get(&base)
        .call()
        .unwrap_or_else(|e| e.into_response().unwrap())
        .status();
    assert_ne!(read, STATUS_FORBIDDEN);
    handle.stop();
}
