use super::{api_segments, split};

const ENCODED_STEP: &str = "ci%40dev%2Fci_watch";
const STEP: &str = "ci@dev/ci_watch";
const ENCODED_TASK: &str = "implement%23t1";
const TASK: &str = "implement#t1";
const PLAIN: &str = "LOC-99";
const MALFORMED: &str = "50%zz%";
const ACCENTED: &str = "d%C3%A9ploiement";
const ACCENTED_DECODED: &str = "déploiement";

#[test]
fn decodes_the_reserved_characters_of_a_step_or_task_id() {
    assert_eq!(aidp_util::url::decode_path(ENCODED_STEP), STEP);
    assert_eq!(aidp_util::url::decode_path(ENCODED_TASK), TASK);
    assert_eq!(aidp_util::url::decode_path(ACCENTED), ACCENTED_DECODED);
}

#[test]
fn leaves_plain_and_malformed_segments_as_written() {
    assert_eq!(aidp_util::url::decode_path(PLAIN), PLAIN);
    assert_eq!(aidp_util::url::decode_path(MALFORMED), MALFORMED);
}

#[test]
fn splits_before_decoding_so_an_encoded_slash_stays_in_its_segment() {
    let path = format!("flows/{PLAIN}/steps/{ENCODED_STEP}/retry");
    assert_eq!(split(&path)[3], STEP);
    assert_eq!(split(&path).len(), 5);
}

#[test]
fn an_api_path_drops_its_prefix_and_decodes_its_names() {
    assert_eq!(
        api_segments("/api/projects/my%20app/"),
        ["projects", "my app"]
    );
    assert!(api_segments("/api/").is_empty());
}

#[test]
fn a_segment_that_would_become_a_path_stays_encoded() {
    assert_eq!(
        api_segments("/api/tickets/..%2F..%2Fx/%2E%2E/a%5Cb"),
        ["tickets", "..%2F..%2Fx", "%2E%2E", "a%5Cb"]
    );
}
