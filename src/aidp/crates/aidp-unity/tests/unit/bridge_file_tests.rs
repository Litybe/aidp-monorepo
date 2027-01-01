use super::*;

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
