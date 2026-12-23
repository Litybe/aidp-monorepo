use aidp_core::process_runner::ScriptedProcessRunner;
use super::*;

/// The layout names the Claude Code home files the neutral crates used to hardcode.
#[test]
fn the_layout_names_the_claude_home_files() {
    let provider = ClaudeCodeProvider::new(Arc::new(ScriptedProcessRunner::new()));
    let layout = provider.layout();
    assert_eq!(layout.agents_dir.as_deref(), Some(".claude/agents"));
    assert_eq!(layout.commands_dir.as_deref(), Some(".claude/commands"));
    assert_eq!(layout.skills_dir.as_deref(), Some(".claude/skills"));
    assert_eq!(
        layout.settings_file.as_deref(),
        Some(".claude/settings.json")
    );
    assert_eq!(layout.transcripts_dir.as_deref(), Some(".claude/projects"));
    assert_eq!(
        layout.transcripts_env.as_deref(),
        Some("AIDP_CLAUDE_PROJECTS_DIR")
    );
}
