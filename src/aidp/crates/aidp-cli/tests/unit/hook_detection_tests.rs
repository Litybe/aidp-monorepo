use super::*;
use aidp_testkit::temp_workspace::TempWorkspace;

const SETTINGS_NAME: &str = "settings.json";
const RUN_SUMMARY_ONLY: &str = r#"{
  "hooks": {
"Stop": [
  { "hooks": [ { "type": "command", "command": "aidp run summary --hook" } ] }
]
  }
}
"#;
const RETIRED_CI_HOOKS_ONLY: &str = r#"{
  "hooks": {
"Stop": [
  { "hooks": [ { "type": "command", "command": "aidp ci hook stop" } ] }
]
  }
}
"#;

/// The run-summary Stop hook alone counts as installed hooks, not as the removed guard hooks.
#[test]
fn run_summary_only_settings_detected_as_hooks_installed() {
    let workspace = TempWorkspace::new("hook-detect");
    let path = workspace.child(SETTINGS_NAME);
    std::fs::write(&path, RUN_SUMMARY_ONLY).unwrap();
    assert!(settings_has_aidp_hook(&path));
    assert!(!settings_has_guard_hooks(&path));
}

/// The retired CI autopilot hooks alone no longer count as installed aidp hooks.
#[test]
fn retired_ci_hooks_alone_are_not_aidp_hooks() {
    let workspace = TempWorkspace::new("hook-detect-ci");
    let path = workspace.child(SETTINGS_NAME);
    std::fs::write(&path, RETIRED_CI_HOOKS_ONLY).unwrap();
    assert!(!settings_has_aidp_hook(&path));
}

/// A permission naming the skill, or a removed guard, is not an installed hook.
#[test]
fn a_mention_outside_the_hook_commands_is_not_an_installed_hook() {
    let workspace = TempWorkspace::new("hook-detect-mention");
    let path = workspace.child(SETTINGS_NAME);
    let settings = r#"{
      "permissions": { "allow": ["Read(~/.claude/skills/ai-dev-pipeline/**)", "Bash(aidp run summary)"] },
      "hooks": { "PostToolUse": [ { "hooks": [ { "type": "command", "command": "aidp scope check" } ] } ] }
    }"#;
    std::fs::write(&path, settings).unwrap();

    assert!(!settings_has_aidp_hook(&path));
}
