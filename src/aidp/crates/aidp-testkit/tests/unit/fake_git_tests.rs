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
fn a_binary_diff_of_a_worktree_applies_to_another_and_ls_files_names_the_untracked() {
    let root = tempfile::tempdir().unwrap();
    let (work, other) = (root.path().join("work"), root.path().join("other"));
    std::fs::create_dir_all(&work).unwrap();
    let fake = FakeGit::new();
    fake.seed(&work, None, "main", &[("a.txt", "one\n")]);
    fake.run(&work, &["worktree", "add", "--detach", other.to_str().unwrap(), "HEAD"])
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
    fake.run(&work, &["apply", patch.to_str().unwrap()]).unwrap();
    assert_eq!(std::fs::read_to_string(work.join("a.txt")).unwrap(), "two\n");
    assert_eq!(std::fs::read_to_string(work.join("new.txt")).unwrap(), "new\n");
    assert!(fake.unsupported().is_empty(), "{:?}", fake.unsupported());
}
