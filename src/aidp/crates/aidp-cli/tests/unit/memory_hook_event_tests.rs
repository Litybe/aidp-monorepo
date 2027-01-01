use super::MemoryHookEvent;

#[test]
fn a_reply_names_its_event_as_claude_code_does() {
    assert_eq!(MemoryHookEvent::SessionStart.hook_name(), "SessionStart");
    assert_eq!(MemoryHookEvent::Prompt.hook_name(), "UserPromptSubmit");
    assert_eq!(MemoryHookEvent::SubagentStart.hook_name(), "SubagentStart");
}
