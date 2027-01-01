use super::*;

const OTHER_PROGRAM: &str = "gh";

#[test]
fn another_program_and_any_spawn_are_refused_and_recorded() {
    let fake = FakeGit::new();
    let other = ProcessSpec::new(OTHER_PROGRAM);
    let refused = fake.output(&other).unwrap_err().to_string();
    assert!(refused.starts_with(constants::PROGRAM_REFUSED), "{refused}");
    assert!(fake.spawn(&ProcessSpec::new(GIT_PROGRAM)).is_err());
    assert_eq!(fake.unsupported().len(), 2);
}

#[test]
#[should_panic(expected = "fake git cannot")]
fn a_tree_that_cannot_be_written_fails_the_test() {
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("not-a-directory");
    std::fs::write(&file, "").unwrap();
    FakeGit::new().seed(&file, None, "main", &[("a.txt", "a")]);
}

#[test]
fn log_lists_the_files_of_each_commit_with_name_only() {
    let workspace = tempfile::tempdir().unwrap();
    let fake = FakeGit::new();
    fake.seed(workspace.path(), None, "main", &[("a.txt", "a")]);
    let listed = fake.run(workspace.path(), &["log", "--format=%s", "--name-only"]);
    assert_eq!(listed.unwrap(), "initial\na.txt");
}

#[test]
fn a_clone_switches_to_a_remote_branch_and_hides_a_skip_worktree_file() {
    let workspace = crate::temp_workspace::TempWorkspace::new("fake-git-clone");
    let (source, clone) = (workspace.child("source"), workspace.child("clone"));
    let fake = FakeGit::new();
    fake.seed(&source, None, "main", &[("a.txt", "a")]);
    fake.run(&source, &["switch", "-c", "feat/x"]).unwrap();
    fake.run(&source, &["switch", "main"]).unwrap();
    fake.clone_repo(&source, &clone);
    let listed = fake
        .run(&clone, &["ls-remote", "--heads", "origin", "feat/x"])
        .unwrap();
    assert!(listed.ends_with("refs/heads/feat/x"), "{listed}");
    fake.run(&clone, &["switch", "feat/x"]).unwrap();
    let current = fake.run(&clone, &["branch", "--show-current"]).unwrap();
    assert_eq!(current, "feat/x");
    fake.run(&clone, &["update-index", "--skip-worktree", "a.txt"])
        .unwrap();
    std::fs::write(clone.join("a.txt"), "local").unwrap();
    assert_eq!(fake.run(&clone, &["status", "--porcelain"]).unwrap(), "");
    assert_eq!(fake.run(&clone, &["ls-files", "-v"]).unwrap(), "S a.txt");
}

#[test]
fn a_binary_diff_of_a_worktree_applies_to_another_and_ls_files_names_the_untracked() {
    let root = tempfile::tempdir().unwrap();
    let (work, other) = (root.path().join("work"), root.path().join("other"));
    std::fs::create_dir_all(&work).unwrap();
    let fake = FakeGit::new();
    fake.seed(&work, None, "main", &[("a.txt", "one\n")]);
    fake.run(
        &work,
        &[
            "worktree",
            "add",
            "--detach",
            other.to_str().unwrap(),
            "HEAD",
        ],
    )
    .unwrap();
    std::fs::write(other.join("a.txt"), "two\n").unwrap();
    std::fs::write(other.join("new.txt"), "new\n").unwrap();
    assert_eq!(
        fake.run(&other, &["ls-files", "-o", "--exclude-standard", "-z"]),
        Ok("new.txt\0".to_string())
    );
    fake.run(&other, &["add", "-A"]).unwrap();
    let args = ["diff", "--cached", "--binary", "HEAD"].map(String::from);
    let patch = root.path().join("change.patch");
    std::fs::write(&patch, fake.exec(&other, &args).stdout).unwrap();
    fake.run(&work, &["apply", patch.to_str().unwrap()])
        .unwrap();
    assert_eq!(
        std::fs::read_to_string(work.join("a.txt")).unwrap(),
        "two\n"
    );
    assert_eq!(
        std::fs::read_to_string(work.join("new.txt")).unwrap(),
        "new\n"
    );
    assert!(fake.unsupported().is_empty(), "{:?}", fake.unsupported());
}

fn seeded(
    tag: &str,
) -> (
    crate::temp_workspace::TempWorkspace,
    std::path::PathBuf,
    FakeGit,
) {
    let root = crate::temp_workspace::TempWorkspace::new(tag);
    let workspace = root.child("work");
    std::fs::create_dir_all(&workspace).unwrap();
    let fake = FakeGit::new();
    let origin = root.child("origin.git");
    fake.seed(&workspace, Some(&origin), "main", &[("dir/a.txt", "a")]);
    (root, workspace, fake)
}

#[test]
fn checkout_detach_without_a_target_keeps_the_files_and_leaves_the_branch() {
    let (_root, workspace, fake) = seeded("fake-git-detach");
    std::fs::write(workspace.join("dir/a.txt"), "local").unwrap();
    fake.run(&workspace, &["checkout", "--detach"]).unwrap();
    let head = fake.run(&workspace, &["rev-parse", "--abbrev-ref", "HEAD"]);
    assert_eq!(head.unwrap(), "HEAD");
    let kept = std::fs::read_to_string(workspace.join("dir/a.txt")).unwrap();
    assert_eq!(kept, "local");
}

#[test]
fn worktree_add_of_a_branch_known_only_on_origin_creates_it() {
    let (root, workspace, fake) = seeded("fake-git-guess-remote");
    fake.run(&workspace, &["push", "origin", "main:feat/x"])
        .unwrap();
    let lane = root.child("lane");
    fake.run(
        &workspace,
        &["worktree", "add", lane.to_str().unwrap(), "feat/x"],
    )
    .unwrap();
    let head = fake.run(&lane, &["rev-parse", "--abbrev-ref", "HEAD"]);
    assert_eq!(head.unwrap(), "feat/x");
}

#[test]
fn branch_force_moves_a_free_branch_and_refuses_a_checked_out_one() {
    let (_root, workspace, fake) = seeded("fake-git-branch-force");
    fake.run(&workspace, &["branch", "other"]).unwrap();
    assert!(fake.run(&workspace, &["branch", "other"]).is_err());
    fake.run(&workspace, &["branch", "-f", "other", "main"])
        .unwrap();
    assert!(fake.run(&workspace, &["branch", "-f", "main"]).is_err());
}

#[test]
fn changed_keeps_the_first_character_of_an_unstaged_path() {
    let (_root, workspace, fake) = seeded("fake-git-changed");
    std::fs::write(workspace.join("dir/a.txt"), "local").unwrap();
    assert_eq!(fake.changed(&workspace, "HEAD").unwrap(), ["dir/a.txt"]);
}

#[test]
fn is_ancestor_follows_the_direction_of_history() {
    let workspace = tempfile::tempdir().unwrap();
    let dir = workspace.path();
    let fake = FakeGit::new();
    fake.seed(dir, None, "main", &[("a.txt", "a")]);
    fake.run(dir, &["branch", "old"]).unwrap();
    std::fs::write(dir.join("a.txt"), "b").unwrap();
    fake.run(dir, &["add", "."]).unwrap();
    fake.run(dir, &["commit", "-q", "-m", "next"]).unwrap();
    let ancestor = |first, second| fake.run(dir, &["merge-base", "--is-ancestor", first, second]);
    assert!(ancestor("old", "main").is_ok());
    assert!(ancestor("main", "old").is_err());
}

#[test]
fn pull_refuses_to_fast_forward_a_branch_with_several_merge_heads() {
    let workspace = tempfile::tempdir().unwrap();
    let dir = workspace.path();
    let fake = FakeGit::new();
    fake.seed(dir, None, "main", &[("a.txt", "a")]);
    for head in ["refs/heads/main", "refs/heads/feat/x"] {
        fake.run(dir, &["config", "--add", "branch.main.merge", head])
            .unwrap();
    }
    let refused = fake.run(dir, &["pull", "--ff-only"]).unwrap_err();
    assert!(
        refused.to_string().contains(constants::SEVERAL_MERGE_HEADS),
        "{refused}"
    );
}
