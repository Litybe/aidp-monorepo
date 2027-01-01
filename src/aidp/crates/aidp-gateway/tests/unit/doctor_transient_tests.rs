use super::*;
use aidp_core::models::enums::run_status::RunStatus;
use aidp_gateway_base::models::native_run_start::StartNativeRun;
use aidp_gateway_base::models::native_stage_view::NativeStageView;
use aidp_testkit::temp_workspace::TempWorkspace;
use std::path::Path;

const REPLY_MAX_BYTES: u64 = 64 * 1024;
const REPORT: &str = "report";
const REPLY_REJECTED: &str =
    "reply rejected after one repair: output `report` points to `report.md`, which does not exist";
const REPORT_REPLY: &str = "{\"status\": \"done\", \"summary\": \"timeouts mesurés depuis waits fixes\\nunity_lane.py applique --filter\", \"outputs\": {}, \"signals\": {}}";
const PROSE_REPLY: &str = "Les timeouts mesurés depuis waits fixes.\n\n```json\n{\"status\": \"done\", \"summary\": \"unity_lane.py applique --filter\", \"outputs\": {}, \"signals\": {}}\n```\n";
const LANE_TIMEOUT_REASON: &str =
    "blocked: unity-lane — PlayMode complet et lots filtrés en timeout Unity (exit 2); compile OK";
const MCP_TIMEOUT_REPLY: &str = "MCP server unity-mcp: connection timed out (CONNECT_TIMEOUT)";

fn paused_run(run_dir: &Path, reason: &str) -> NativeRunView {
    let mut stage = NativeStageView::pending(REPORT);
    stage.reason = Some(reason.to_string());
    NativeRunView {
        run_id: REPORT.to_string(),
        template_id: REPORT.to_string(),
        status: RunStatus::Paused,
        reason: Some(reason.to_string()),
        workspace: run_dir.to_path_buf(),
        run_dir: run_dir.to_path_buf(),
        request: StartNativeRun::default(),
        pending_gate: None,
        started_at: String::new(),
        ended_at: None,
        plan: Vec::new(),
        stages: vec![stage],
        autonomous: true,
        assumptions: Vec::new(),
        escalations: Vec::new(),
        detail_purged: false,
    }
}

fn run_with_reply(workspace: &TempWorkspace, reason: &str, reply: &str) -> NativeRunView {
    let run_dir = workspace.child("run");
    std::fs::create_dir_all(run_dir.join(REPORT)).unwrap();
    std::fs::write(run_dir.join(REPORT).join(REPLY_FILE), reply).unwrap();
    paused_run(&run_dir, reason)
}

fn classify_failure(
    detail: &str,
    view: Option<&NativeRunView>,
    max_bytes: u64,
) -> Option<Transient> {
    let mut text = detail.to_string();
    if let Some(view) = view {
        text.push('\n');
        text.push_str(&failure_text(view, max_bytes));
    }
    classify(&text)
}

#[test]
fn the_prose_of_a_reply_envelope_is_never_a_unity_lane_timeout() {
    for reply in [REPORT_REPLY, PROSE_REPLY] {
        let workspace = TempWorkspace::new("transient-prose");
        let view = run_with_reply(&workspace, REPLY_REJECTED, reply);
        assert_eq!(
            classify_failure(REPLY_REJECTED, Some(&view), REPLY_MAX_BYTES),
            None,
            "{reply}"
        );
    }
}

#[test]
fn a_unity_lane_timeout_reason_is_still_recognised() {
    let workspace = TempWorkspace::new("transient-lane");
    let view = run_with_reply(&workspace, LANE_TIMEOUT_REASON, REPORT_REPLY);
    assert_eq!(
        classify_failure(LANE_TIMEOUT_REASON, Some(&view), REPLY_MAX_BYTES),
        Some(Transient::UnityTestLane)
    );
}

#[test]
fn a_provider_error_written_in_place_of_a_reply_is_still_recognised() {
    let workspace = TempWorkspace::new("transient-raw");
    let view = run_with_reply(&workspace, REPLY_REJECTED, MCP_TIMEOUT_REPLY);
    assert_eq!(
        classify_failure(REPLY_REJECTED, Some(&view), REPLY_MAX_BYTES),
        Some(Transient::McpConnect)
    );
}

#[test]
fn an_mcp_connect_timeout_is_recognised() {
    for text in [
        "stage implement failed: CONNECT_TIMEOUT",
        "MCP server unity-mcp: connection timed out after 30s",
        "mcp server pixellab connection timeout",
    ] {
        assert_eq!(classify(text), Some(Transient::McpConnect), "{text}");
    }
}

#[test]
fn a_unity_compile_gate_timeout_is_recognised() {
    for text in [
        "Unity compile gate timed out after 300 s",
        "compile gate: timeout waiting for the editor",
    ] {
        assert_eq!(classify(text), Some(Transient::UnityCompile), "{text}");
    }
}

#[test]
fn a_unity_test_lane_timeout_is_not_a_compile_gate() {
    for text in [
        "blocked: unity-lane — PlayMode complet et lots filtrés en timeout Unity (exit 2); compile OK",
        "unity_lane timed out",
    ] {
        assert_eq!(classify(text), Some(Transient::UnityTestLane), "{text}");
    }
    assert_eq!(
        classify("Unity compile: no compile result after 300 s, timed out"),
        Some(Transient::UnityCompile)
    );
}

#[test]
fn a_lost_session_is_recognised() {
    for text in [
        "session lost while the stage ran",
        "No conversation found with session ID 1234",
        "Session expired",
    ] {
        assert_eq!(classify(text), Some(Transient::SessionLost), "{text}");
    }
}

#[test]
fn an_overloaded_or_rate_limited_api_is_recognised() {
    for text in [
        "API Error: 529 overloaded_error",
        "rate_limit_error: slow down",
        "You have hit your usage limit",
        "HTTP 429 Too Many Requests",
    ] {
        assert_eq!(classify(text), Some(Transient::ApiOverload), "{text}");
    }
}

#[test]
fn a_spent_quota_is_an_overload_too() {
    for text in [
        "You've hit your limit",
        "quota exceeded",
        "RESOURCE_EXHAUSTED",
        "error 429",
    ] {
        assert_eq!(classify(text), Some(Transient::ApiOverload), "{text}");
    }
}

#[test]
fn a_real_failure_is_not_a_passing_fault() {
    for text in [
        "implement: needs_review",
        "correction did not converge",
        "test passed=false: 3 assertions failed",
        "",
    ] {
        assert_eq!(classify(text), None, "{text}");
    }
}

#[test]
fn every_fault_maps_to_its_category() {
    assert_eq!(
        Transient::McpConnect.category(),
        DoctorCategory::McpConnectTimeout
    );
    assert_eq!(
        Transient::UnityCompile.category(),
        DoctorCategory::UnityCompileTimeout
    );
    assert_eq!(
        Transient::SessionLost.category(),
        DoctorCategory::SessionLost
    );
}

#[test]
fn the_art_templates_are_told_apart() {
    assert!(is_art_template("art-produce"));
    assert!(is_art_template("art-fix"));
    assert!(is_art_template("pixelart"));
    assert!(!is_art_template("unity-implement"));
    assert!(!is_art_template("flow-doctor"));
}

/// Run 821: an output-contract rejection plus replies that merely mention `unity_lane.py` and
/// "timeouts" on other lines is not a hung test lane.
#[test]
fn an_output_contract_rejection_is_not_a_hung_test_lane() {
    let text = "report: reply rejected after one repair: output `knowledge-proposals` points to `D:/x/report/knowledge-proposals.json`, which does not exist
                \"reason\": \"unity_lane.py applique --filter a chaque mode\"
                \"choice\": \"timeouts mesures depuis waits fixes\"";
    assert_eq!(classify(text), None);
    assert_eq!(
        classify(
            "stage failed
unity_lane.py applique --filter
timeouts mesures"
        ),
        None
    );
    assert_eq!(
        classify(
            "reply rejected after one repair
unity-lane timed out"
        ),
        None
    );
}
