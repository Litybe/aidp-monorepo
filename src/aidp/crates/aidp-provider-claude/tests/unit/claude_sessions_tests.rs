use super::*;
use crate::claude_paths::project_slug;
use std::fs;

const PROJECT_A: &str = "C:\\CODE\\alpha";
const PROJECT_B: &str = "C:\\CODE\\beta";

fn projects(home: &std::path::Path) -> std::path::PathBuf {
    home.join(".claude").join("projects")
}

fn write_transcript(home: &Path, project: &str, id: &str, body: &str) {
    let dir = slug_dir(&projects(home), project);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join(format!("{id}.jsonl")), body).unwrap();
}

fn user_line(text: &str) -> String {
    format!("{{\"type\":\"user\",\"message\":{{\"role\":\"user\",\"content\":\"{text}\"}}}}\n")
}

#[test]
fn slug_replaces_non_alphanumerics() {
    assert_eq!(project_slug("C:\\CODE\\AIDP\\TODO"), "C--CODE-AIDP-TODO");
    assert_eq!(
        project_slug("C:\\Users\\a.vuk-ext\\.claude"),
        "C--Users-a-vuk-ext--claude"
    );
}

#[test]
fn list_returns_only_requested_project() {
    let home = tempfile::tempdir().unwrap();
    write_transcript(home.path(), PROJECT_A, "aaa-1", &user_line("hello alpha"));
    write_transcript(home.path(), PROJECT_B, "bbb-1", &user_line("hello beta"));
    let sessions = list(&projects(home.path()), PROJECT_A);
    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0].id, "aaa-1");
    assert_eq!(sessions[0].first_prompt, "hello alpha");
}

#[test]
fn first_prompt_skips_bad_lines_and_truncates() {
    let home = tempfile::tempdir().unwrap();
    let long = "x".repeat(100);
    let body = format!(
        "not json\n{{\"type\":\"assistant\"}}\n{{\"type\":\"user\",\"message\":{{\"content\":[{{\"type\":\"text\",\"text\":\"{long}\"}}]}}}}\n"
    );
    write_transcript(home.path(), PROJECT_A, "s1", &body);
    assert_eq!(
        list(&projects(home.path()), PROJECT_A)[0]
            .first_prompt
            .chars()
            .count(),
        60
    );
}

#[test]
fn list_of_missing_directory_is_empty() {
    let home = tempfile::tempdir().unwrap();
    assert!(list(&projects(home.path()), PROJECT_A).is_empty());
}

#[test]
fn find_unknown_id_is_not_found() {
    let home = tempfile::tempdir().unwrap();
    write_transcript(home.path(), PROJECT_A, "aaa-1", &user_line("hi"));
    assert!(matches!(
        find(&projects(home.path()), PROJECT_A, "zzz"),
        Err(AgentError::NotFound(_))
    ));
    assert!(find(&projects(home.path()), PROJECT_A, "aaa-1").is_ok());
    assert!(matches!(
        find(&projects(home.path()), PROJECT_B, "aaa-1"),
        Err(AgentError::NotFound(_))
    ));
}

#[test]
fn find_rejects_traversal_id() {
    let home = tempfile::tempdir().unwrap();
    let too_long = "a".repeat(65);
    for id in ["../x", "a/b", "a\\b", "", too_long.as_str()] {
        assert!(
            matches!(
                find(&projects(home.path()), PROJECT_A, id),
                Err(AgentError::NotFound(_))
            ),
            "{id}"
        );
    }
}

const ENTRY_CLI: &str = "cli";
const ENTRY_DESKTOP: &str = "claude-desktop";
const ENTRY_HEADLESS: &str = "sdk-cli";

fn head_line(entrypoint: &str, sidechain: bool, text: &str) -> String {
    format!(
        "{{\"type\":\"user\",\"isSidechain\":{sidechain},\"cwd\":\"C:\\\\CODE\\\\alpha\",\"gitBranch\":\"main\",\"timestamp\":\"2026-01-02T03:04:05Z\",\"entrypoint\":\"{entrypoint}\",\"message\":{{\"role\":\"user\",\"content\":\"{text}\"}}}}\n"
    )
}

const COST_LINE: &str = "{\"type\":\"cost-state\",\"totalCostUSD\":1.5,\"modelUsage\":{\"small\":{\"costUSD\":0.1},\"big\":{\"costUSD\":1.4}}}\n";

fn set_mtime(home: &Path, project: &str, id: &str, secs: u64) {
    let file = slug_dir(&projects(home), project).join(format!("{id}.jsonl"));
    let time = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(secs);
    fs::File::options()
        .write(true)
        .open(file)
        .unwrap()
        .set_modified(time)
        .unwrap();
}

#[test]
fn list_all_keeps_interactive_sessions_with_fields_newest_first() {
    let home = tempfile::tempdir().unwrap();
    write_transcript(
        home.path(),
        PROJECT_A,
        "old",
        &head_line(ENTRY_CLI, false, "first"),
    );
    let desktop = format!("{}{COST_LINE}", head_line(ENTRY_DESKTOP, false, "second"));
    write_transcript(home.path(), PROJECT_B, "new", &desktop);
    set_mtime(home.path(), PROJECT_A, "old", 1_000_000);
    set_mtime(home.path(), PROJECT_B, "new", 2_000_000);
    let sessions = SessionScan::default().list_all(&projects(home.path()));
    let ids: Vec<&str> = sessions.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(ids, ["new", "old"]);
    let new = &sessions[0];
    assert_eq!(new.entrypoint, ENTRY_DESKTOP);
    assert_eq!(new.cwd, PROJECT_A);
    assert_eq!(new.git_branch.as_deref(), Some("main"));
    assert_eq!(new.first_prompt, "second");
    assert_eq!(new.started.as_deref(), Some("2026-01-02T03:04:05Z"));
    assert_eq!(new.cost_usd, Some(1.5));
    assert_eq!(new.model.as_deref(), Some("big"));
    assert_eq!(sessions[1].entrypoint, ENTRY_CLI);
    assert_eq!(sessions[1].cost_usd, None);
}

#[test]
fn list_all_skips_headless_sidechain_userless_and_subdirectories() {
    let home = tempfile::tempdir().unwrap();
    write_transcript(
        home.path(),
        PROJECT_A,
        "head",
        &head_line(ENTRY_HEADLESS, false, "x"),
    );
    write_transcript(
        home.path(),
        PROJECT_A,
        "side",
        &head_line(ENTRY_CLI, true, "x"),
    );
    write_transcript(home.path(), PROJECT_A, "none", "{\"type\":\"summary\"}\n");
    write_transcript(
        home.path(),
        PROJECT_A,
        "ok",
        &head_line(ENTRY_CLI, false, "x"),
    );
    let nested = slug_dir(&projects(home.path()), PROJECT_A)
        .join("ok")
        .join("subagents");
    fs::create_dir_all(&nested).unwrap();
    fs::write(
        nested.join("agent-1.jsonl"),
        head_line(ENTRY_CLI, false, "x"),
    )
    .unwrap();
    let sessions = SessionScan::default().list_all(&projects(home.path()));
    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0].id, "ok");
}

#[test]
fn list_all_reuses_cache_until_the_file_changes() {
    let home = tempfile::tempdir().unwrap();
    write_transcript(
        home.path(),
        PROJECT_A,
        "a",
        &head_line(ENTRY_CLI, false, "one"),
    );
    let mut scan = SessionScan::default();
    scan.list_all(&projects(home.path()));
    assert_eq!(scan.parsed, 1);
    scan.list_all(&projects(home.path()));
    assert_eq!((scan.scanned, scan.parsed), (1, 0));
    write_transcript(
        home.path(),
        PROJECT_A,
        "a",
        &head_line(ENTRY_CLI, false, "changed"),
    );
    let sessions = scan.list_all(&projects(home.path()));
    assert_eq!(scan.parsed, 1);
    assert_eq!(sessions[0].first_prompt, "changed");
}

#[test]
fn clean_prompt_removes_harness_blocks() {
    assert_eq!(
        clean_prompt("<system-reminder a=\"1\">noise</system-reminder>  real\n text"),
        "real text"
    );
}

#[test]
fn clean_prompt_removes_unclosed_block_to_end() {
    assert_eq!(clean_prompt("keep <system-reminder>never closed"), "keep");
}

#[test]
fn clean_prompt_unwraps_slash_command() {
    let raw = "<command-message>foo</command-message><command-name>/foo</command-name><command-args>bar baz</command-args>";
    assert_eq!(clean_prompt(raw), "/foo bar baz");
}

#[test]
fn clean_prompt_unwraps_pasted_content() {
    assert_eq!(
        clean_prompt("see <pasted_content id=\"1\">the log</pasted_content> now"),
        "see the log now"
    );
}

#[test]
fn clean_prompt_leaves_other_tags() {
    assert_eq!(
        clean_prompt("fix <div class=\"a\">x</div>"),
        "fix <div class=\"a\">x</div>"
    );
}

#[test]
fn array_content_skips_reminder_only_part() {
    let body = "{\"type\":\"user\",\"message\":{\"content\":[{\"type\":\"text\",\"text\":\"<system-reminder>x</system-reminder>\"},{\"type\":\"text\",\"text\":\"real ask\"}]}}\n";
    let home = tempfile::tempdir().unwrap();
    write_transcript(home.path(), PROJECT_A, "s2", body);
    assert_eq!(
        list(&projects(home.path()), PROJECT_A)[0].first_prompt,
        "real ask"
    );
    assert_eq!(prompt_of(body).unwrap(), "real ask");
}

#[test]
fn tags_only_record_is_skipped_for_next_prompt() {
    let body = format!(
        "{}{}",
        user_line("<system-reminder>x</system-reminder>"),
        user_line("second")
    );
    let home = tempfile::tempdir().unwrap();
    write_transcript(home.path(), PROJECT_A, "s3", &body);
    assert_eq!(
        list(&projects(home.path()), PROJECT_A)[0].first_prompt,
        "second"
    );
    let file = slug_dir(&projects(home.path()), PROJECT_A).join("s3.jsonl");
    assert_eq!(first_prompt(&file), "second");
}

#[test]
fn persisted_cache_is_reused_and_changed_files_reparsed() {
    let home = tempfile::tempdir().unwrap();
    write_transcript(
        home.path(),
        PROJECT_A,
        "a",
        &head_line(ENTRY_CLI, false, "one"),
    );
    write_transcript(
        home.path(),
        PROJECT_A,
        "b",
        &head_line(ENTRY_CLI, false, "two"),
    );
    let file = home.path().join(SESSION_CACHE_FILE);
    let mut first = SessionScan::default();
    first.list_all(&projects(home.path()));
    first.save(&file).unwrap();
    let mut second = SessionScan::load(&file);
    assert_eq!(second.list_all(&projects(home.path())).len(), 2);
    assert_eq!((second.scanned, second.parsed), (2, 0));
    write_transcript(
        home.path(),
        PROJECT_A,
        "a",
        &head_line(ENTRY_CLI, false, "changed"),
    );
    let sessions = second.list_all(&projects(home.path()));
    assert_eq!(second.parsed, 1);
    assert!(sessions.iter().any(|s| s.first_prompt == "changed"));
}

#[test]
fn unreadable_cache_file_seeds_nothing() {
    let home = tempfile::tempdir().unwrap();
    let file = home.path().join(SESSION_CACHE_FILE);
    fs::write(&file, "not json").unwrap();
    assert!(SessionScan::load(&file).cache.is_empty());
}

#[test]
fn monster_head_line_is_skipped_and_prompt_still_found() {
    let home = tempfile::tempdir().unwrap();
    let monster = format!(
        "{{\"type\":\"file-history-snapshot\",\"pad\":\"{}\"}}\n",
        "x".repeat(MAX_HEAD_LINE_BYTES as usize + 10)
    );
    let body = format!("{monster}{}", head_line(ENTRY_CLI, false, "after monster"));
    write_transcript(home.path(), PROJECT_A, "m", &body);
    let sessions = SessionScan::default().list_all(&projects(home.path()));
    assert_eq!(sessions[0].first_prompt, "after monster");
}

/// A harness or sub-agent line is never the prompt a session is listed by.
#[test]
fn meta_and_sidechain_lines_are_not_the_listed_prompt() {
    let body = format!(
        "{{\"type\":\"user\",\"isMeta\":true,\"message\":{{\"content\":\"caveat\"}}}}\n{{\"type\":\"user\",\"isSidechain\":true,\"message\":{{\"content\":\"side\"}}}}\n{}",
        user_line("real ask")
    );
    let home = tempfile::tempdir().unwrap();
    write_transcript(home.path(), PROJECT_A, "s4", &body);
    let dir = projects(home.path());
    assert_eq!(list(&dir, PROJECT_A)[0].first_prompt, "real ask");
}

/// The session cache never lands in a state directory a guarded process only inherited.
#[test]
fn cache_file_refuses_an_inherited_state_dir() {
    let home = tempfile::tempdir().unwrap();
    let dir = home.path().to_string_lossy().to_string();
    let _env = aidp_testkit::env_guard::EnvGuard::with(&[
        ("AIDP_GATEWAY_DIR", Some(dir.as_str())),
        ("AIDP_ALLOW_DEFAULT_STATE", None),
    ]);
    let _inherited = aidp_testkit::env_guard::EnvGuard::with(&[("AIDP_GATEWAY_DIR_ACK", None)]);
    assert_eq!(cache_file(), None);
}
