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
fn log_lists_the_files_of_each_commit_with_name_only() {
    let workspace = tempfile::tempdir().unwrap();
    let fake = FakeGit::new();
    fake.seed(workspace.path(), None, "main", &[("a.txt", "a")]);
    let listed = fake.run(workspace.path(), &["log", "--format=%s", "--name-only"]);
    assert_eq!(listed.unwrap(), "initial\na.txt");
}
