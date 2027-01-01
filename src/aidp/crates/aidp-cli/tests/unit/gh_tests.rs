use super::*;

const LOGIN: &str = "Alice-Dev";
const LOGIN_LOWER: &str = "alice-dev";
const OTHER_LOGIN: &str = "bob";

/// An absent filter accepts every author.
#[test]
fn author_filter_absent_accepts_everyone() {
    assert!(author_matches(None, LOGIN));
}

/// The author filter ignores ASCII case.
#[test]
fn author_filter_ignores_case() {
    assert!(author_matches(Some(LOGIN_LOWER), LOGIN));
}

/// A different login is rejected.
#[test]
fn author_filter_rejects_other_login() {
    assert!(!author_matches(Some(OTHER_LOGIN), LOGIN));
}

#[test]
fn review_threads_resolve_the_pull_request_once() {
    let state = aidp_testkit::temp_workspace::bound_tempdir();
    let _gateway = aidp_testkit::env_guard::EnvGuard::set(
        aidp_util::env::GATEWAY_DIR_ENV,
        state.path().to_str().unwrap(),
    );
    let runner = aidp_testkit::scripted_runner::ScriptedRunner::new()
        .rule("pr view", 0, r#"{"number":7}"#)
        .with_default_stdout(
            r#"{"data":{"viewer":{"login":"me"},"repository":{"pullRequest":{"reviewThreads":{"pageInfo":{"hasNextPage":false,"endCursor":null},"nodes":[]}}}}}"#,
        );
    aidp_integrations::gh::with_runner(runner.runner(), || {
        review_threads_command(Some("7"), Some("o/r"), true)
    })
    .unwrap();
    let views = runner
        .argvs()
        .iter()
        .filter(|argv| argv.join(" ").contains("pr view"))
        .count();
    assert_eq!(views, 1);
}
