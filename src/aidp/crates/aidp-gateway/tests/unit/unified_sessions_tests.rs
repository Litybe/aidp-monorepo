use super::*;
use serde_json::json;

fn file(id: &str, cwd: &str, modified: &str) -> (String, ExternalSessionSummary) {
    (
        "claude".to_string(),
        ExternalSessionSummary {
            id: id.to_string(),
            cwd: cwd.to_string(),
            git_branch: None,
            first_prompt: "p".to_string(),
            started: None,
            modified: modified.to_string(),
            entrypoint: "cli".to_string(),
            cost_usd: None,
            model: None,
        },
    )
}

fn record(id: &str, kind: &str, resume: Option<&str>, cwd: &str, started: &str) -> SessionRecord {
    serde_json::from_value(json!({
        "id": id,
        "projectId": "p",
        "projectName": "p",
        "cwd": cwd,
        "engine": "prompt",
        "permissionMode": "default",
        "status": "done",
        "startedAt": started,
        "origin": { "kind": kind },
        "providerSessionId": resume,
        "title": "chat",
    }))
    .unwrap()
}

#[test]
fn chats_join_transcripts_sorted_by_modified_with_plain_paths() {
    let merged = merge(
        vec![file("f1", "C:/a", "2026-01-02")],
        vec![
            record("d1", "studio-chat", Some("c1"), r"\\?\C:\b", "2026-01-03"),
            record("d2", "studio-chat", Some("f1"), "C:/a", "2026-01-04"),
            record("d3", "studio-chat", None, "C:/a", "2026-01-05"),
            record("d4", "flow", Some("c4"), "C:/a", "2026-01-06"),
        ],
        None,
    );
    let ids: Vec<_> = merged.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(ids, ["c1", "f1"]);
    assert_eq!(merged[0].cwd, r"C:\b");
    assert_eq!(merged[0].daemon_id.as_deref(), Some("d1"));
    assert_eq!(merged[1].origin, "external");
}

#[test]
fn origin_filter_selects_one_side() {
    let files = || vec![file("f1", "C:/a", "2026-01-02")];
    let records = || {
        vec![
            record("d1", "studio-chat", None, "C:/a", "2026-01-03"),
            record("d4", "flow", None, "C:/a", "2026-01-06"),
        ]
    };
    let external = merge(files(), records(), Some("external"));
    assert_eq!(external.len(), 1);
    let chats = merge(files(), records(), Some("studio-chat"));
    assert_eq!(chats.len(), 1);
    assert_eq!(chats[0].id, "d1");
    assert!(chats[0].session.is_some());
}

#[test]
fn several_origins_are_listed_together() {
    let records = vec![
        record("d1", "studio-chat", None, "C:/a", "2026-01-03"),
        record("d2", "run", None, "C:/a", "2026-01-04"),
        record("d3", "pr-fix", None, "C:/a", "2026-01-05"),
    ];
    let merged = merge(Vec::new(), records, Some("run,pr-fix"));
    let ids: Vec<_> = merged.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(ids, ["d3", "d2"]);
}

/// A live session shows the branch checked out now; an ended one the branch of its launch, and an old
/// record only reads its own worktree, because a shared checkout has moved on.
#[test]
fn rows_carry_the_branch_of_the_session() {
    let workspace = aidp_testkit::temp_workspace::TempWorkspace::new("unified-branch");
    let checkout = workspace.child("checkout");
    let worktree = workspace.child("worktree");
    let admin = checkout.join(".git/worktrees/one");
    std::fs::create_dir_all(&admin).unwrap();
    std::fs::create_dir_all(&worktree).unwrap();
    std::fs::write(checkout.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
    std::fs::write(admin.join("HEAD"), "ref: refs/heads/feat/GH-1\n").unwrap();
    std::fs::write(
        worktree.join(".git"),
        format!("gitdir: {}\n", admin.display()),
    )
    .unwrap();
    let branch = |cwd: &Path, live: bool, recorded: Option<&str>| {
        let mut row = record("d1", "run", None, cwd.to_str().unwrap(), "2026-01-03");
        if live {
            row.status = aidp_gateway_base::models::enums::session_status::SessionStatus::Running;
        }
        row.workspace =
            serde_json::from_value(json!({ "kind": "path", "path": cwd, "branch": recorded }))
                .unwrap();
        let merged = merge(Vec::new(), vec![row], Some("run"));
        let shown = merged[0].git_branch.clone();
        let session = merged[0].session.as_ref().unwrap();
        assert_eq!(session.workspace.as_ref().unwrap().branch, shown);
        shown
    };
    assert_eq!(
        branch(&checkout, true, Some("old")).as_deref(),
        Some("main")
    );
    assert_eq!(
        branch(&checkout, false, Some("old")).as_deref(),
        Some("old")
    );
    assert_eq!(branch(&checkout, false, None), None);
    assert_eq!(branch(&worktree, false, None).as_deref(), Some("feat/GH-1"));
}

#[test]
fn chats_and_workflows_are_split() {
    let (workflows, chats) = split_workflows(daemon_origins(Some("studio-chat,run,flow,pr-fix")));
    assert_eq!(workflows, ["run", "flow", "pr-fix"]);
    assert_eq!(chats, ["studio-chat"]);
}

/// The CLI decides for the chats it knows, the age for the others; pinned, live and workflow sessions stay.
#[test]
fn ended_chats_follow_the_archives_of_their_cli() {
    let recent = "2026-01-09T00:00:00.000Z";
    let old = "2026-01-02T00:00:00.000Z";
    let chat = |id: &str, started: &str| record(id, "studio-chat", Some(id), "C:/a", started);
    let mut pinned = chat("pinned", old);
    pinned.pinned = true;
    let mut live = chat("live", old);
    live.status = aidp_gateway_base::models::enums::session_status::SessionStatus::Idle;
    let mut records = vec![
        chat("archived", recent),
        chat("kept", old),
        chat("unknown-recent", recent),
        chat("unknown-old", old),
        pinned,
        live,
        record("workflow", "run", Some("workflow"), "C:/a", old),
    ];
    let archived = HashMap::from([
        ("archived".to_string(), true),
        ("kept".to_string(), false),
        ("pinned".to_string(), true),
        ("live".to_string(), true),
    ]);
    let now = "2026-01-10T00:00:00Z".parse().unwrap();
    follow_cli_archives(&mut records, &archived, now);
    let hidden: Vec<_> = records
        .iter()
        .filter(|record| record.archived)
        .map(|record| record.id.as_str())
        .collect();
    assert_eq!(hidden, ["archived", "unknown-old"]);
}
