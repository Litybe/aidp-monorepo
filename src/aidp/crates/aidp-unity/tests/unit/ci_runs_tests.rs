use super::{latest_report, progress_file, run_dir};
use crate::models::constants::ci_tests::RUN_FILE;
use crate::models::CiRunInfo;
use crate::{models::enums::CiRunState, TestPlatform};

const RUN_ID: &str = "1";
const BRANCH: &str = "feat/GH-1";
const DONE: &str =
    "{\"event\":\"run_started\",\"at\":1000,\"tests\":[]}\n{\"event\":\"run_finished\",\"at\":2000}\n";

#[test]
fn a_run_is_finished_only_once_play_mode_is() {
    let root = tempfile::tempdir().unwrap();
    let dir = run_dir(root.path(), RUN_ID).unwrap();
    std::fs::create_dir_all(&dir).unwrap();
    let info = CiRunInfo {
        run_id: RUN_ID.to_string(),
        repository: "owner/game".to_string(),
        branch: BRANCH.to_string(),
        url: String::new(),
        started_at: "1970-01-01T00:00:01Z".to_string(),
    };
    std::fs::write(dir.join(RUN_FILE), serde_json::to_vec(&info).unwrap()).unwrap();
    let state = || {
        latest_report(root.path(), "game", |branch| branch == BRANCH, 3_000)
            .unwrap()
            .run
            .state
    };
    std::fs::write(progress_file(&dir, TestPlatform::EditMode), DONE).unwrap();
    assert_eq!(state(), CiRunState::Running);
    std::fs::write(progress_file(&dir, TestPlatform::PlayMode), DONE).unwrap();
    assert_eq!(state(), CiRunState::Finished);
}
