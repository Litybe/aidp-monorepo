use super::deadline_passed;
use std::time::Duration;

#[test]
fn the_deadline_is_reached_exactly_at_its_value() {
    let deadline = Duration::from_secs(8);
    assert!(!deadline_passed(Duration::from_millis(7999), deadline));
    assert!(deadline_passed(deadline, deadline));
    assert!(deadline_passed(Duration::from_secs(9), deadline));
}

#[test]
fn the_deadline_never_exceeds_the_hard_cap() {
    let cap = crate::models::constants::memory_hook::HOOK_DEADLINE_CAP;
    assert!(deadline_passed(cap, Duration::MAX));
    assert!(!deadline_passed(
        cap - Duration::from_millis(1),
        Duration::MAX
    ));
}

#[test]
fn it_ask_model_pipes_the_prompt_to_claude_and_returns_its_text_reply() {
    let workspace = aidp_testkit::TempWorkspace::new("ask-model");
    let shim = aidp_testkit::ProcShim::new("claude", &workspace);
    shim.set_stdout("distilled reply");
    let _home = aidp_testkit::EnvGuard::home(workspace.path());
    let _env = aidp_testkit::EnvGuard::unset("AIDP_CLAUDE_BIN");
    let scratch = workspace.path().join("scratch");
    std::fs::create_dir_all(&scratch).unwrap();

    let reply = super::ask_model("note text", &scratch).unwrap();

    assert_eq!(reply, "distilled reply");
    let argv = shim.argv();
    assert_eq!(argv[0], "-p");
    assert_eq!(
        &argv[3..],
        [
            "--tools",
            "",
            "--no-session-persistence",
            "--strict-mcp-config",
            "--setting-sources",
            "project",
            "--output-format",
            "text"
        ]
    );
}
