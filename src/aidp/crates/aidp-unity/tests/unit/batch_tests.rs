use super::*;

const PROJECT: &str = "proj";
const RESULTS: &str = "out/r.xml";
const LOG: &str = "out/r.log";
const DOTTED_NAME: &str = "Game.Tests.Alpha";
const SEMICOLON_NAME: &str = "Game.Tests.Beta(1;2)";
const EXPECTED_FILTER: &str = "^Game\\.Tests\\.Alpha$;^Game\\.Tests\\.Beta\\(1.2\\)$";
const UNKNOWN_CODE: i32 = 3;

fn args(platform: TestPlatform, filter: &[String]) -> Vec<String> {
    build_args(
        Path::new(PROJECT),
        platform,
        Path::new(RESULTS),
        Path::new(LOG),
        filter,
    )
}

#[test]
fn edit_mode_is_headless_and_play_mode_is_not() {
    let edit = args(TestPlatform::EditMode, &[]);
    let play = args(TestPlatform::PlayMode, &[]);
    assert!(edit.contains(&FLAG_NO_GRAPHICS.to_string()));
    assert!(!play.contains(&FLAG_NO_GRAPHICS.to_string()));
    assert_eq!(edit[0], FLAG_BATCH_MODE);
    assert!(edit.contains(&FLAG_NO_BURST.to_string()));
    assert!(play.contains(&FLAG_NO_BURST.to_string()));
    assert!(!edit.contains(&FLAG_TEST_FILTER.to_string()));
}

#[test]
fn arguments_carry_project_platform_results_and_log() {
    let play = args(TestPlatform::PlayMode, &[]);
    let position = |flag: &str| play.iter().position(|arg| arg == flag).unwrap();
    assert_eq!(play[position(FLAG_PROJECT_PATH) + 1], PROJECT);
    assert_eq!(play[position(FLAG_TEST_PLATFORM) + 1], "PlayMode");
    assert_eq!(play[position(FLAG_TEST_RESULTS) + 1], RESULTS);
    assert_eq!(play[position(FLAG_LOG_FILE) + 1], LOG);
    assert!(play.contains(&FLAG_RUN_TESTS.to_string()));
}

#[test]
fn filter_is_anchored_escaped_and_semicolon_becomes_any_character() {
    let filter = vec![DOTTED_NAME.to_string(), SEMICOLON_NAME.to_string()];
    assert_eq!(filter_argument(&filter), EXPECTED_FILTER);
    let play = args(TestPlatform::PlayMode, &filter);
    assert_eq!(play.last().unwrap(), EXPECTED_FILTER);
}

#[test]
fn exit_codes_map_to_ok_failed_or_infra() {
    assert!(check_exit(EXIT_OK).unwrap());
    assert!(!check_exit(EXIT_TESTS_FAILED).unwrap());
    assert!(matches!(
        check_exit(UNKNOWN_CODE),
        Err(UnityError::UnexpectedExit { code: UNKNOWN_CODE })
    ));
}

#[test]
fn a_result_that_cannot_be_read_is_not_reported_as_missing() {
    let path = || PathBuf::from("EditMode.xml");
    let absent = std::io::Error::from(std::io::ErrorKind::NotFound);
    assert_eq!(
        unread_result(path(), &absent).to_string(),
        "test result file missing: EditMode.xml"
    );
    let denied = std::io::Error::new(std::io::ErrorKind::PermissionDenied, "access denied");
    assert_eq!(
        unread_result(path(), &denied).to_string(),
        "unreadable EditMode.xml: access denied"
    );
}

#[test]
fn a_platform_report_keeps_the_platform_spelling() {
    let report = PlatformReport::infra(TestPlatform::PlayMode, "boom".to_string(), 1);
    let text = serde_json::to_string(&report).unwrap();
    assert!(text.starts_with(r#"{"schema":1,"platform":"PlayMode","ok":false,"#));
    assert_eq!(
        serde_json::from_str::<PlatformReport>(&text).unwrap(),
        report
    );
}
