use super::*;
use crate::models::constants::agent_jobs::AGENT_JOBS_DIR;
use crate::models::constants::session_sql::EVENTS_FILE_SUFFIX;

#[test]
fn a_directory_is_removed_only_when_absolute_named_and_without_parent_steps() {
    let root = tempfile::tempdir().unwrap();
    let jobs = root.path().join("run").join(AGENT_JOBS_DIR);
    std::fs::create_dir_all(&jobs).unwrap();
    assert!(!remove_dir(Path::new(""), AGENT_JOBS_DIR, true));
    assert!(!remove_dir(Path::new(AGENT_JOBS_DIR), AGENT_JOBS_DIR, true));
    assert!(!remove_dir(
        Path::new("run/agent-jobs"),
        AGENT_JOBS_DIR,
        true
    ));
    assert!(!remove_dir(
        &root.path().join("run").join("other"),
        AGENT_JOBS_DIR,
        true
    ));
    assert!(!remove_dir(
        &root.path().join("run/../run/agent-jobs"),
        AGENT_JOBS_DIR,
        true
    ));
    assert!(jobs.exists());
    assert!(remove_dir(&jobs, AGENT_JOBS_DIR, true));
    assert!(!jobs.exists());
}

#[test]
fn a_file_is_removed_only_when_its_name_is_the_plain_id_and_suffix() {
    let root = tempfile::tempdir().unwrap();
    let file = root.path().join(format!("s1{EVENTS_FILE_SUFFIX}"));
    std::fs::write(&file, "x").unwrap();
    assert!(!remove_file(&file, "", EVENTS_FILE_SUFFIX));
    assert!(!remove_file(&file, "..", EVENTS_FILE_SUFFIX));
    assert!(!remove_file(&file, "s2", EVENTS_FILE_SUFFIX));
    assert!(file.exists());
    assert!(remove_file(&file, "s1", EVENTS_FILE_SUFFIX));
    assert!(!file.exists());
}
