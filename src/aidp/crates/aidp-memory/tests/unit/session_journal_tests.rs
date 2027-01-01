use super::*;

const TRANSCRIPT: &str = include_str!("../fixtures/sessions/transcript.jsonl");
const PROJECT: &str = "pixelhood";
const SESSION: &str = "abcdef1234567890";

fn journal() -> SessionJournal {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("session.jsonl");
    std::fs::write(&path, TRANSCRIPT).unwrap();
    read_transcript(&path).unwrap()
}

#[test]
fn a_transcript_gives_prompts_files_commits_and_final_reply() {
    let journal = journal();
    assert_eq!(journal.session_id, SESSION);
    assert_eq!(
        journal.prompts,
        ["Corrige le dash du joueur", "Oui, committe"]
    );
    assert_eq!(journal.prompt_count, 2);
    assert_eq!(journal.files, ["D:/game/Assets/Player.cs"]);
    assert_eq!(journal.commits, ["fix(player): dash conserve la vitesse"]);
    assert_eq!(journal.last_reply.as_deref(), Some("Commit fait."));
    assert_eq!(journal.branch.as_deref(), Some("fix/dash"));
    assert_eq!(journal.started.as_deref(), Some("2026-11-08T10:15:14.000Z"));
    assert_eq!(journal.ended.as_deref(), Some("2026-11-08T10:16:10.000Z"));
}

#[test]
fn the_note_path_is_stable_and_dated() {
    assert_eq!(
        journal().relative_path(),
        Path::new("2026-11").join("2026-11-08-abcdef12.md")
    );
}

#[test]
fn the_note_lists_the_sections() {
    let note = journal().render(PROJECT);
    assert!(note.starts_with(&format!("---\nsession: {SESSION}\nproject: {PROJECT}\n")));
    assert!(note.contains("# Session Corrige le dash du joueur\n"));
    assert!(note.contains("## Commits\n\n- fix(player): dash conserve la vitesse\n"));
}

#[test]
fn a_heredoc_and_a_here_string_give_the_subject() {
    let heredoc = "git commit -q -F - <<'EOF'\nfeat: sujet\n\ncorps\nEOF";
    assert_eq!(commit_subject(heredoc).as_deref(), Some("feat: sujet"));
    let here_string = "git commit -m @'\nfix: autre\n'@";
    assert_eq!(commit_subject(here_string).as_deref(), Some("fix: autre"));
    assert_eq!(commit_subject("git status"), None);
}

#[test]
fn a_pipeline_session_and_a_single_question_are_not_kept() {
    let mut pipeline = journal();
    pipeline.prompts[0] = format!("{PIPELINE_PROMPT_PREFIX}test`");
    assert!(!pipeline.worth_keeping());
    let question = SessionJournal {
        started: Some("2026-11-08T10:15:14.000Z".to_string()),
        prompts: vec!["Une question".to_string()],
        prompt_count: 1,
        ..Default::default()
    };
    assert!(!question.worth_keeping());
    assert!(journal().worth_keeping());
}

fn grown_transcript(lines: usize) -> String {
    let all: Vec<&str> = TRANSCRIPT.lines().collect();
    let kept = all[..lines.min(all.len())].join("\n");
    format!("{kept}\n")
}

#[test]
fn a_transcript_read_in_three_steps_equals_the_one_shot_read() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("session.jsonl");
    let total = TRANSCRIPT.lines().count();
    let mut cursor = None;
    for step in [total / 3, 2 * total / 3, total] {
        std::fs::write(&path, grown_transcript(step)).unwrap();
        cursor = Some(read_transcript_from(&path, cursor).unwrap());
    }
    assert_eq!(cursor.unwrap().journal, journal());
}

#[test]
fn a_partial_last_line_is_left_for_the_next_read() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("session.jsonl");
    let full = grown_transcript(usize::MAX);
    let cut = full.len() - 20;
    std::fs::write(&path, &full[..cut]).unwrap();
    let first = read_transcript_from(&path, None).unwrap();
    assert!(first.offset < cut as u64);
    std::fs::write(&path, &full).unwrap();
    let second = read_transcript_from(&path, Some(first)).unwrap();
    assert_eq!(second.journal, journal());
    assert_eq!(second.offset, full.len() as u64);
}

#[test]
fn a_replaced_or_truncated_transcript_is_read_again_from_the_start() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("session.jsonl");
    std::fs::write(&path, TRANSCRIPT).unwrap();
    let cursor = read_transcript_from(&path, None).unwrap();
    let replaced = TRANSCRIPT.replace("Corrige le dash du joueur", "Corrige le saut du joueur");
    std::fs::write(&path, &replaced).unwrap();
    let again = read_transcript_from(&path, Some(cursor.clone())).unwrap();
    assert_eq!(again.journal.prompts[0], "Corrige le saut du joueur");
    assert_eq!(again.journal.prompt_count, 2);
    std::fs::write(&path, grown_transcript(2)).unwrap();
    let shorter = read_transcript_from(&path, Some(cursor)).unwrap();
    assert_eq!(shorter.journal, read_transcript(&path).unwrap());
}

#[test]
fn a_complete_line_with_invalid_utf8_is_skipped() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("session.jsonl");
    let full = grown_transcript(usize::MAX);
    let mut bytes = b"\xff\xfe\n".to_vec();
    bytes.extend_from_slice(full.as_bytes());
    std::fs::write(&path, &bytes).unwrap();
    let cursor = read_transcript_from(&path, None).unwrap();
    assert_eq!(cursor.offset, bytes.len() as u64);
    assert_eq!(cursor.journal, journal());
}

#[test]
fn a_field_or_a_block_of_another_type_is_ignored_alone() {
    let mut journal = SessionJournal::default();
    let prompt = r#"{"type":"user","sessionId":7,"gitBranch":["x"],"isMeta":"true","message":{"content":[3,{"type":"text","text":"garde"}]}}"#;
    let reply = r#"{"type":"assistant","message":{"content":[{"type":"tool_use","name":"Edit","input":{"file_path":5,"notebook_path":"a.ipynb"}}]}}"#;
    assert!(read_line(prompt, &mut journal));
    assert!(read_line(reply, &mut journal));
    assert_eq!(journal.prompts, ["garde"]);
    assert_eq!(journal.files, ["a.ipynb"]);
    assert_eq!(journal.session_id, "");
    assert_eq!(journal.branch, None);
}
