//! `aidp gateway stop` posts to `/api/gateway/shutdown` and prints the daemon's answer.

use crate::common::{aidp, workspace};
use aidp_testkit::fake_http::{json_response, serve_once};

const REQUEST_LINE: &str = "POST /api/gateway/shutdown ";
const ACCEPTED: &str = "202 Accepted";
const ANSWER_BODY: &str = "{\"stopping\":true,\"alreadyStopping\":false}";

#[test]
fn stop_posts_the_shutdown_route() {
    let (url, server) = serve_once(json_response(ACCEPTED, ANSWER_BODY));
    let ws = workspace();
    let output = aidp(&ws)
        .args(["gateway", "stop", "--url", &url])
        .output()
        .expect("gateway stop should execute");
    let request = server.join().expect("server thread").text();
    assert!(request.starts_with(REQUEST_LINE), "{request}");
    assert!(output.status.success(), "{output:?}");
    assert!(String::from_utf8_lossy(&output.stdout).contains("\"stopping\""));
}
