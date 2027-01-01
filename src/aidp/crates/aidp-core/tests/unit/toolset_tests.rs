use super::*;
use crate::models::pipeline::Stage;

const ENFORCEMENTS: [ToolEnforcement; 2] = [ToolEnforcement::Off, ToolEnforcement::Strict];

/// The plan's own required assertion: an assertion on the matrix itself,
/// for every enforcement value — executor must never come back restricted.
#[test]
fn executor_is_never_restricted() {
    assert!(
        tools_for("executor").is_none(),
        "the matrix must define no ToolSet at all for executor"
    );
    for enforcement in ENFORCEMENTS {
        assert_eq!(
            agent_type_for("executor", enforcement),
            "executor",
            "executor must resolve to the bare role (enforcement={enforcement:?})"
        );
    }
}

#[test]
fn off_always_emits_the_bare_role_for_every_known_role() {
    for role in ["analyzer", "planner", "reviewer", "executor", "custom-role"] {
        assert_eq!(
            agent_type_for(role, ToolEnforcement::Off),
            role,
            "enforcement=off must never substitute a role (role={role:?})"
        );
    }
}

#[test]
fn strict_restricts_the_three_read_only_roles() {
    for role in ["analyzer", "planner", "reviewer"] {
        assert!(tools_for(role).is_some());
        assert_eq!(
            agent_type_for(role, ToolEnforcement::Strict),
            format!("aidp-{role}-ro"),
            "role={role:?}"
        );
    }
}

#[test]
fn strict_leaves_an_unknown_custom_role_unchanged() {
    assert_eq!(
        agent_type_for("some-template-specific-role", ToolEnforcement::Strict),
        "some-template-specific-role"
    );
}

#[test]
fn read_only_allowlist_keeps_bash_and_denies_the_editing_tools() {
    let ts = tools_for("reviewer").expect("reviewer has a matrix entry");
    assert!(
        ts.allow.contains(&"Bash"),
        "see module doc: Bash stays, deliberately weakening this allowlist"
    );
    for t in ["Edit", "Write", "MultiEdit", "NotebookEdit"] {
        assert!(ts.deny.contains(&t));
        assert!(!ts.allow.contains(&t));
    }
}

#[test]
fn render_registry_md_embeds_tools_line_and_source_body_verbatim() {
    let out = render_registry_md("reviewer", "sonnet", "You are the reviewer.\nBe careful.\n")
        .expect("reviewer has a matrix entry");
    assert!(out.starts_with("---\nname: aidp-reviewer-ro\n"));
    assert!(out.contains("model: sonnet\n"));
    assert!(out.contains(
        "tools: Read, Grep, Glob, Bash, TodoWrite, AskUserQuestion, mcp__rag__rag_search\n"
    ));
    assert!(out.ends_with("You are the reviewer.\nBe careful.\n"));
}

#[test]
fn render_registry_md_is_none_for_an_unrestricted_role() {
    assert!(render_registry_md("executor", "sonnet", "body").is_none());
}

#[test]
fn missing_agent_toolsets_reports_every_needed_type_when_the_registry_is_absent() {
    let pipe = fixture_pipeline(vec![
        Stage {
            agent: Some("reviewer".into()),
            ..bare_stage("review")
        },
        Stage {
            agent: Some("executor".into()),
            ..bare_stage("code")
        },
    ]);
    let missing = missing_agent_toolsets(&pipe, None);
    assert_eq!(missing, vec!["aidp-reviewer-ro".to_string()]);
}

#[test]
fn missing_agent_toolsets_is_empty_once_the_registry_has_the_file_and_tools_line() {
    let dir = std::env::temp_dir().join(format!(
        "aidp-toolset-test-{}-{}",
        std::process::id(),
        "registry-present"
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("aidp-reviewer-ro.md"),
        "---\nname: aidp-reviewer-ro\ntools: Read, Grep, Glob, Bash, TodoWrite\n---\nbody\n",
    )
    .unwrap();
    let pipe = fixture_pipeline(vec![Stage {
        agent: Some("reviewer".into()),
        ..bare_stage("review")
    }]);
    let missing = missing_agent_toolsets(&pipe, Some(&dir));
    assert!(missing.is_empty(), "missing: {missing:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

fn fixture_pipeline(stages: Vec<Stage>) -> Pipeline {
    Pipeline {
        version: 5,
        mcp: Vec::new(),
        id: "toolset-test".to_string(),
        name: String::new(),
        description: String::new(),
        kind: "pipeline".into(),
        policy: Vec::new(),
        inputs: Default::default(),
        settings: Default::default(),
        stages,
    }
}

fn bare_stage(name: &str) -> Stage {
    Stage {
        name: name.to_string(),
        description: String::new(),
        policy: Vec::new(),
        skills_by: None,
        r#type: None,
        uses: None,
        composite_entry: None,
        composite_when: vec![],
        agent: None,
        model: None,
        effort: None,
        provider: None,
        skills: Vec::new(),
        needs: Vec::new(),
        inputs: Default::default(),
        outputs: Vec::new(),
        with: Default::default(),
        when: None,
        gate: None,
        scope: None,
        isolation: None,
        tools: None,
        fan_out: None,
        merge_findings: None,
        on_harness_gap: None,
        plan_tasks: None,
        max_iterations: None,
        on_exhausted: None,
        knowledge: None,
        body: Vec::new(),
    }
}

#[test]
fn an_unreadable_agent_definition_is_warned_and_an_absent_one_is_not() {
    let workspace = aidp_testkit::temp_workspace::TempWorkspace::new("toolset-unreadable");
    let dir = workspace.path();
    assert_eq!(
        crate::captured_logs::logs_of(|| assert!(!registry_has_toolset(dir, "reviewer"))),
        ""
    );
    std::fs::write(dir.join("reviewer.md"), [0xC3, 0x28]).unwrap();

    let logs = crate::captured_logs::logs_of(|| assert!(!registry_has_toolset(dir, "reviewer")));

    assert!(logs.contains("reviewer.md"), "{logs}");
}
