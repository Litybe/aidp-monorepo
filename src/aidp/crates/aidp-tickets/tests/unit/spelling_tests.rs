use super::*;

#[test]
fn a_ticket_status_accepts_every_documented_alias() {
    for (input, expected) in [
        ("todo", Status::Todo),
        ("  Todo ", Status::Todo),
        ("queued", Status::Queued),
        ("QUEUED", Status::Queued),
        ("in-progress", Status::InProgress),
        ("in_progress", Status::InProgress),
        ("inprogress", Status::InProgress),
        ("  In-Progress ", Status::InProgress),
        ("in-review", Status::InReview),
        ("in_review", Status::InReview),
        ("inreview", Status::InReview),
        ("done", Status::Done),
        ("blocked", Status::Blocked),
        ("  Blocked ", Status::Blocked),
        ("cancelled", Status::Cancelled),
        ("canceled", Status::Cancelled),
    ] {
        assert_eq!(
            input.parse::<Status>().unwrap_or_else(|e| {
                panic!("`{input}` must parse as {expected:?}, got error: {e}")
            }),
            expected,
            "input `{input}`"
        );
    }
}

#[test]
fn a_ticket_status_rejects_an_unknown_value() {
    let err = "bogus"
        .parse::<Status>()
        .expect_err("an unknown status must error");
    let msg = err.to_string();
    assert!(msg.contains("unknown"), "error must say `unknown`: {msg}");
    assert!(
        msg.contains("todo") && msg.contains("cancelled"),
        "error must list the expected values: {msg}"
    );
}

#[test]
fn a_ticket_source_accepts_github_and_local() {
    for (input, expected) in [
        ("github", Source::Github),
        ("  GitHub ", Source::Github),
        ("GITHUB", Source::Github),
        ("local", Source::Local),
        ("  Local ", Source::Local),
    ] {
        assert_eq!(
            input.parse::<Source>().unwrap_or_else(|e| {
                panic!("`{input}` must parse as {expected:?}, got error: {e}")
            }),
            expected,
            "input `{input}`"
        );
    }
}

#[test]
fn a_ticket_source_rejects_an_unknown_value() {
    let err = "bogus"
        .parse::<Source>()
        .expect_err("an unknown source must error");
    let msg = err.to_string();
    assert!(msg.contains("unknown"), "error must say `unknown`: {msg}");
}
