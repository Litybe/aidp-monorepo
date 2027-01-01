use super::*;
use crate::models::CompileResult;

fn exchange(answer: Option<&str>, abort: bool) -> (Option<u64>, String, usize) {
    let dir = tempfile::tempdir().unwrap();
    let request = dir.path().join("requests").join("a.json");
    let result = dir.path().join("a.json");
    if let Some(body) = answer {
        std::fs::write(&result, body).unwrap();
    }
    let mut looks = 0;
    let read = request_and_wait::<u64>(
        &request,
        &result,
        "{}",
        Duration::ZERO,
        Duration::ZERO,
        &|_| {},
        &mut || {
            looks += 1;
            abort
        },
    )
    .unwrap();
    (read, std::fs::read_to_string(&request).unwrap(), looks)
}

#[test]
fn the_request_is_written_and_the_answer_read_before_any_give_up() {
    assert_eq!(exchange(Some("7"), true), (Some(7), "{}".to_string(), 0));
    assert_eq!(exchange(Some("half"), false), (None, "{}".to_string(), 1));
    assert_eq!(exchange(None, true), (None, "{}".to_string(), 1));
}

#[test]
fn a_compile_result_with_a_field_of_another_type_is_no_answer_yet() {
    let dir = tempfile::tempdir().unwrap();
    let result = dir.path().join("a.json");
    for body in [
        r#"{"ok":true,"errors":null}"#,
        r#"{"ok":"yes","errors":[]}"#,
    ] {
        std::fs::write(&result, body).unwrap();
        assert_eq!(read_json::<CompileResult>(&result), None, "{body}");
    }
}
