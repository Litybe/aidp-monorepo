use super::{is_small_file, stage_files};

#[test]
fn only_the_accepted_files_of_the_stage_directories_are_listed() {
    let run = tempfile::tempdir().unwrap();
    let stage = run.path().join("verify");
    std::fs::create_dir_all(&stage).unwrap();
    std::fs::write(run.path().join("top.md"), "out").unwrap();
    std::fs::write(stage.join("reply.md"), "ok").unwrap();
    std::fs::write(stage.join("big.md"), "too long").unwrap();
    let found: Vec<_> = stage_files(run.path(), |entry| is_small_file(entry, 2)).collect();
    assert_eq!(found, [stage.join("reply.md")]);
}
