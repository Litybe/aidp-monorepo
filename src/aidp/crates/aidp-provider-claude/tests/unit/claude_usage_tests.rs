use super::*;

fn fixture(name: &str) -> String {
    std::fs::read_to_string(
        concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/agent-jsonl/").to_string() + name,
    )
    .unwrap()
}

fn setup_tmp(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("aidp-provider-claude-usage-test-{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn it_dedup_last_wins_per_message_id() {
    let tmp = setup_tmp("dedup-last-wins");
    let jsonl = tmp.join("agent-fx01.jsonl");
    std::fs::write(&jsonl, fixture("agent-fx01.jsonl")).unwrap();

    let usage = extract_from_agent_jsonl(&jsonl).unwrap();

    assert_eq!(usage.input_tokens, 3);
    assert_eq!(usage.output_tokens, 728);
    assert_eq!(usage.cache_creation_input_tokens, 60_317);
    assert_eq!(usage.cache_read_input_tokens, 19_236);
    assert_eq!(usage.billable_total, 80_284);
    assert_eq!(usage.total_tokens, 731);

    let raw_sum_input = 5u64;
    let raw_sum_output = 740u64;
    let raw_sum_cache_write = 96_061u64;
    let raw_sum_cache_read = 57_708u64;
    assert_ne!(usage.input_tokens, raw_sum_input);
    assert_ne!(usage.output_tokens, raw_sum_output);
    assert_ne!(usage.cache_creation_input_tokens, raw_sum_cache_write);
    assert_ne!(usage.cache_read_input_tokens, raw_sum_cache_read);

    std::fs::remove_dir_all(&tmp).ok();
}

#[test]
fn it_scan_run_agents_attributes_stage_and_task() {
    let tmp = setup_tmp("scan-run-agents");

    let wf_dir = tmp
        .join("projects")
        .join("C--ws-demo")
        .join("s1")
        .join("subagents")
        .join("workflows")
        .join("wf_fx");
    std::fs::create_dir_all(&wf_dir).unwrap();

    std::fs::write(wf_dir.join("agent-fx01.jsonl"), fixture("agent-fx01.jsonl")).unwrap();
    std::fs::write(
        wf_dir.join("agent-fx01.meta.json"),
        fixture("agent-fx01.meta.json"),
    )
    .unwrap();
    std::fs::write(wf_dir.join("agent-fx02.jsonl"), fixture("agent-fx02.jsonl")).unwrap();
    std::fs::write(wf_dir.join("agent-fx03.jsonl"), fixture("agent-fx03.jsonl")).unwrap();
    std::fs::write(wf_dir.join("journal.jsonl"), fixture("journal.jsonl")).unwrap();

    let workspace_root_for_cwd = PathBuf::from("C:/ws/demo");
    let results = scan_run_agents_since(
        &tmp.join("projects"),
        &workspace_root_for_cwd,
        "20260101-000000-0001",
        None,
    );

    assert_eq!(
        results.len(),
        2,
        "expected fx01 + fx02 only, fx03 excluded by run filter"
    );
    assert!(!results.iter().any(|a| a.agent_id == "fx03"));

    let fx02 = results
        .iter()
        .find(|a| a.agent_id == "fx02")
        .expect("fx02 present");
    assert_eq!(fx02.stage.as_deref(), Some("implement"));
    assert_eq!(fx02.task_id.as_deref(), Some("t2"));

    std::fs::remove_dir_all(&tmp).ok();
}

#[test]
fn confirm_cwd_reads_a_bounded_prefix_of_a_huge_first_line() {
    let tmp = setup_tmp("confirm-cwd-huge");
    let jsonl = tmp.join("agent-big.jsonl");
    let huge = "x".repeat(8 * 1024 * 1024);
    let line =
        format!(r#"{{"cwd":"C:\\ws\\demo","sessionId":"s","message":{{"content":"{huge}"}}}}"#);
    std::fs::write(
        &jsonl,
        format!(
            "{line}
"
        ),
    )
    .unwrap();

    assert!(confirm_cwd(&jsonl, "C:/ws/demo"));
    assert!(!confirm_cwd(&jsonl, "C:/ws/other"));

    std::fs::remove_dir_all(&tmp).ok();
}

#[test]
fn confirm_cwd_rejects_a_transcript_without_cwd_in_the_prefix() {
    let tmp = setup_tmp("confirm-cwd-late");
    let jsonl = tmp.join("agent-late.jsonl");
    let pad = "x".repeat(CWD_PREFIX_BYTES as usize);
    std::fs::write(
        &jsonl,
        format!(r#"{{"message":{{"content":"{pad}"}},"cwd":"C:/ws/demo"}}"#),
    )
    .unwrap();

    assert!(!confirm_cwd(&jsonl, "C:/ws/demo"));

    std::fs::remove_dir_all(&tmp).ok();
}

#[test]
fn it_scan_run_agents_since_skips_transcripts_older_than_the_run() {
    let tmp = setup_tmp("scan-since");
    let wf_dir = tmp
        .join("projects")
        .join("elsewhere")
        .join("s1")
        .join("subagents");
    std::fs::create_dir_all(&wf_dir).unwrap();
    std::fs::write(wf_dir.join("agent-fx01.jsonl"), fixture("agent-fx01.jsonl")).unwrap();
    let ws = PathBuf::from("C:/ws/demo");

    let all = scan_run_agents_since(&tmp.join("projects"), &ws, "20260101-000000-0001", None);
    assert_eq!(all.len(), 1, "fallback scan still attributes by cwd");

    let future = aidp_util::time::iso_millis(chrono::Utc::now() + chrono::Duration::days(1));
    let none = scan_run_agents_since(
        &tmp.join("projects"),
        &ws,
        "20260101-000000-0001",
        Some(&future),
    );
    assert!(none.is_empty());

    std::fs::remove_dir_all(&tmp).ok();
}

#[test]
fn find_agent_jsonl_finds_the_workflow_layout() {
    let tmp = setup_tmp("find-agent-jsonl");
    let projects_dir = tmp.join("projects");

    let v4_dir = projects_dir
        .join("proj-v4")
        .join("sess-v4")
        .join("subagents");
    std::fs::create_dir_all(&v4_dir).unwrap();
    std::fs::write(v4_dir.join("agent-v4id.jsonl"), "{}").unwrap();

    let v7_dir = projects_dir
        .join("proj-v7")
        .join("sess-v7")
        .join("subagents")
        .join("workflows")
        .join("wf_run1");
    std::fs::create_dir_all(&v7_dir).unwrap();
    std::fs::write(v7_dir.join("agent-v7id.jsonl"), "{}").unwrap();

    let found_v4 = find_agent_jsonl(&projects_dir, "sess-v4", "v4id").unwrap();
    assert_eq!(found_v4, v4_dir.join("agent-v4id.jsonl"));

    let found_v7 = find_agent_jsonl(&projects_dir, "sess-v7", "v7id").unwrap();
    assert_eq!(found_v7, v7_dir.join("agent-v7id.jsonl"));

    std::fs::remove_dir_all(&tmp).ok();
}

#[test]
fn an_assistant_line_with_content_blocks_is_counted() {
    let tmp = setup_tmp("content-blocks");
    let wf_dir = tmp
        .join("projects")
        .join("C--ws-demo")
        .join("s1")
        .join("subagents")
        .join("workflows")
        .join("wf_fx");
    std::fs::create_dir_all(&wf_dir).unwrap();
    let marker = fixture("agent-fx02.jsonl");
    let marker = marker.lines().next().expect("first line");
    let answer = r#"{"type":"assistant","message":{"id":"m","content":[{"type":"text","text":"done"}],"usage":{"input_tokens":10,"output_tokens":40}}}"#;
    std::fs::write(
        wf_dir.join("agent-fx02.jsonl"),
        format!("{marker}\n{answer}\n"),
    )
    .unwrap();

    let results = scan_run_agents_since(
        &tmp.join("projects"),
        &PathBuf::from("C:/ws/demo"),
        "20260101-000000-0001",
        None,
    );

    assert_eq!(results.len(), 1);
    assert_eq!(results[0].usage.output_tokens, 40);
    std::fs::remove_dir_all(&tmp).ok();
}
