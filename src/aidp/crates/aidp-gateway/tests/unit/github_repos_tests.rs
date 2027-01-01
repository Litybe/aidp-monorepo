//! Repo validation, clone destination and repo list parsing.

use super::*;

fn project(id: &str, name: &str) -> Project {
    Project {
        id: id.into(),
        name: name.into(),
        path: format!("/p/{name}"),
        runs_count: 0,
        test_checkout: None,
    }
}

#[test]
fn accepts_owner_slash_name() {
    assert_eq!(validate_repo("acme/my-repo_1.x"), Ok("my-repo_1.x"));
}

#[test]
fn rejects_malformed_repos() {
    for bad in [
        "", "acme", "acme/", "/name", "a/b/c", "-a/b", "a/..", "../b", "a/b..c", "a b/c", "a/b;ls",
    ] {
        assert!(validate_repo(bad).is_err(), "{bad}");
    }
}

#[test]
fn clone_root_of_the_config_wins_over_the_project_parents() {
    let fallback = vec![PathBuf::from("/parents")];
    let set = serde_json::json!({ "clone_root": " /d/code " });
    assert_eq!(
        clone_roots(&set, fallback.clone()),
        vec![PathBuf::from("/d/code")]
    );
    for unset in [
        serde_json::json!({}),
        serde_json::json!({ "clone_root": " " }),
    ] {
        assert_eq!(clone_roots(&unset, fallback.clone()), fallback);
    }
}

#[test]
fn plan_needs_a_root() {
    assert!(plan_clone(&[], "x").is_err());
}

#[test]
fn plan_clones_registers_or_refuses() {
    let tmp = tempfile::tempdir().expect("tmp");
    let roots = vec![tmp.path().to_path_buf()];
    let fresh = plan_clone(&roots, "new").expect("plan");
    assert_eq!(
        fresh,
        ClonePlan {
            dest: tmp.path().join("new"),
            already_cloned: false
        }
    );

    std::fs::create_dir_all(tmp.path().join("repo").join(GIT_DIR)).expect("mkdir");
    assert!(plan_clone(&roots, "repo").expect("plan").already_cloned);

    std::fs::create_dir(tmp.path().join("plain")).expect("mkdir");
    assert_eq!(
        plan_clone(&roots, "plain"),
        Err(CLONE_DESTINATION_EXISTS_MESSAGE)
    );
}

#[test]
fn parse_links_projects_case_insensitively() {
    let json = r#"[{"nameWithOwner":"a/Game","name":"Game","description":null,"isPrivate":true,"updatedAt":"2026-01-01T00:00:00Z"},
                   {"nameWithOwner":"a/other","name":"other","description":"d","isPrivate":false,"updatedAt":"x"}]"#;
    let repos = parse_repos(json, &[project("p1", "game")]).expect("parse");
    assert_eq!(repos[0].project_id.as_deref(), Some("p1"));
    assert_eq!(repos[1].project_id, None);
    let out = serde_json::to_value(&repos[0]).expect("json");
    assert_eq!(out["nameWithOwner"], "a/Game");
    assert_eq!(out["isPrivate"], true);
    assert!(out.get("description").is_some());
}
