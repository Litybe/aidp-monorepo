use super::*;
use aidp_agents::AgentSpec;

const USER_TEXT: &str = "my own rules";
const PERSONA: &str = "You are the reviewer.";
const SESSION_ID: &str = "6f1d1b52-0f34-4c63-9a57-1d2a3c4b5e60";

fn spec() -> AgentSpec {
    AgentSpec {
        agentic_method: true,
        persona: Some(PERSONA.to_string()),
        ..AgentSpec::default()
    }
}

fn rules_file(plugin_dir: &Path) -> PathBuf {
    plugin_dir.join(RULES_DIR).join(LOCAL_RULES_FILE)
}

#[test]
fn an_absent_file_gets_the_frontmatter_and_the_block() {
    let merged = merge_method_block(None);
    assert!(merged.starts_with(RULES_FRONTMATTER));
    assert!(merged.contains(&format!("{BLOCK_START}\n{AGENTIC_METHOD}\n{BLOCK_END}")));
}

#[test]
fn the_block_is_replaced_in_place_and_user_text_kept() {
    let existing = format!("before\n{BLOCK_START}\nold\n{BLOCK_END}\nafter\n");
    let merged = merge_method_block(Some(&existing));
    assert!(merged.starts_with("before\n"));
    assert!(merged.ends_with("\nafter\n"));
    assert!(merged.contains(AGENTIC_METHOD));
    assert!(!merged.contains("old"));
}

#[test]
fn a_file_without_markers_gets_the_block_appended() {
    let existing = format!("---\ntrigger: manual\n---\n{USER_TEXT}\n");
    let merged = merge_method_block(Some(&existing));
    assert!(merged.starts_with(&existing.trim_end().to_string()));
    assert!(merged.contains(BLOCK_START));
}

#[test]
fn ensuring_twice_leaves_the_file_unchanged() {
    let dir = tempfile::tempdir().unwrap();
    ensure_method_rules(dir.path()).unwrap();
    let first = std::fs::read_to_string(rules_file(dir.path())).unwrap();
    ensure_method_rules(dir.path()).unwrap();
    assert_eq!(
        std::fs::read_to_string(rules_file(dir.path())).unwrap(),
        first
    );
    assert_eq!(
        std::fs::read_dir(dir.path().join(RULES_DIR))
            .unwrap()
            .count(),
        1
    );
}

#[test]
fn a_missing_plugin_falls_back_to_the_first_message_and_writes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("agy-fast");
    let persona = first_persona(&spec(), Some(&missing)).unwrap();
    assert_eq!(
        persona,
        format!("{AGENTIC_METHOD}{PERSONA_SEPARATOR}{PERSONA}")
    );
    assert!(!missing.exists());
}

#[test]
fn an_installed_plugin_carries_the_method_instead_of_the_message() {
    let dir = tempfile::tempdir().unwrap();
    let persona = first_persona(&spec(), Some(dir.path()));
    assert_eq!(persona.as_deref(), Some(PERSONA));
    assert!(rules_file(dir.path()).is_file());
}

#[test]
fn a_resumed_process_without_the_plugin_gets_no_method() {
    let dir = tempfile::tempdir().unwrap();
    let mut resumed = spec();
    resumed.resume_session_id = Some(SESSION_ID.to_string());
    let persona = first_persona(&resumed, Some(&dir.path().join("agy-fast")));
    assert_eq!(persona.as_deref(), Some(PERSONA));
}

#[test]
fn the_flag_off_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let mut plain = spec();
    plain.agentic_method = false;
    assert_eq!(
        first_persona(&plain, Some(dir.path())).as_deref(),
        Some(PERSONA)
    );
    assert!(!rules_file(dir.path()).exists());
}

const OTHER_TRIGGER_FILE: &str = "---\ntrigger: manual\n---\nmy own rules\n";
const NO_FRONTMATTER_FILE: &str = "my own rules\n";

fn write_rules(plugin_dir: &Path, content: &str) {
    std::fs::create_dir_all(plugin_dir.join(RULES_DIR)).unwrap();
    std::fs::write(rules_file(plugin_dir), content).unwrap();
}

#[test]
fn a_start_without_end_keeps_user_text_over_two_calls() {
    let existing = format!("before\n{BLOCK_START}\nuser text\nafter\n");
    let first = merge_method_block(Some(&existing));
    let second = merge_method_block(Some(&first));
    assert_eq!(first, second);
    assert!(second.contains("before\n") && second.contains("user text\nafter"));
    assert_eq!(second.matches(BLOCK_END).count(), 1);
    assert_eq!(second.matches(AGENTIC_METHOD).count(), 1);
}

#[test]
fn an_end_before_start_is_left_alone_and_stable() {
    let existing = format!("{BLOCK_END}\nuser text\n{BLOCK_START}\n");
    let first = merge_method_block(Some(&existing));
    assert!(first.starts_with(&format!("{BLOCK_END}\nuser text")));
    assert_eq!(merge_method_block(Some(&first)), first);
}

#[test]
fn crlf_outside_the_block_is_preserved() {
    let existing = format!("a\r\nb\r\n{BLOCK_START}\r\nold\r\n{BLOCK_END}\r\nc\r\n");
    let merged = merge_method_block(Some(&existing));
    assert!(merged.starts_with("a\r\nb\r\n"));
    assert!(merged.ends_with("\r\nc\r\n"));
}

#[test]
fn a_file_without_trailing_newline_gets_the_block_appended() {
    let merged = merge_method_block(Some("no newline"));
    assert!(merged.starts_with("no newline\n\n"));
    assert_eq!(merge_method_block(Some(&merged)), merged);
}

#[test]
fn an_empty_file_is_created_with_the_frontmatter() {
    let dir = tempfile::tempdir().unwrap();
    write_rules(dir.path(), " \n");
    ensure_method_rules(dir.path()).unwrap();
    let content = std::fs::read_to_string(rules_file(dir.path())).unwrap();
    assert!(content.starts_with(RULES_FRONTMATTER));
    assert!(content.contains(AGENTIC_METHOD));
}

#[test]
fn a_file_not_always_on_is_untouched_and_the_message_carries_the_method() {
    for content in [OTHER_TRIGGER_FILE, NO_FRONTMATTER_FILE] {
        let dir = tempfile::tempdir().unwrap();
        write_rules(dir.path(), content);
        assert!(ensure_method_rules(dir.path()).is_err());
        assert_eq!(
            std::fs::read_to_string(rules_file(dir.path())).unwrap(),
            content
        );
        let persona = first_persona(&spec(), Some(dir.path())).unwrap();
        assert_eq!(
            persona,
            format!("{AGENTIC_METHOD}{PERSONA_SEPARATOR}{PERSONA}")
        );
    }
}

#[test]
fn an_always_on_file_with_crlf_and_spaces_is_accepted() {
    let dir = tempfile::tempdir().unwrap();
    write_rules(
        dir.path(),
        "---\r\n  trigger: always_on  \r\n---\r\nmine\r\n",
    );
    ensure_method_rules(dir.path()).unwrap();
    assert!(std::fs::read_to_string(rules_file(dir.path()))
        .unwrap()
        .contains(BLOCK_START));
}

#[test]
fn plugin_dir_ignores_empty_and_relative_homes() {
    let spec_home = tempfile::tempdir().unwrap();
    let process_home = tempfile::tempdir().unwrap();
    let user_home = tempfile::tempdir().unwrap();
    let spec_path = spec_home.path().to_str().unwrap();
    let process_path = process_home.path().to_str().unwrap();
    let suffix = |base: &Path| {
        PLUGIN_DIR_PARTS
            .iter()
            .fold(base.to_path_buf(), |p, part| p.join(part))
    };
    assert_eq!(
        plugin_dir_from(Some(spec_path), Some(process_path), None),
        Some(suffix(spec_home.path()))
    );
    assert_eq!(
        plugin_dir_from(Some(" "), Some(process_path), None),
        Some(suffix(process_home.path()))
    );
    assert_eq!(
        plugin_dir_from(
            Some("relative/dir"),
            Some(""),
            Some(user_home.path().to_path_buf())
        ),
        Some(suffix(&user_home.path().join(GEMINI_HOME_DIR)))
    );
    assert_eq!(plugin_dir_from(None, None, None), None);
}
