use super::denies_whole_server;

#[test]
fn an_empty_list_or_the_wildcard_forbids_the_whole_server() {
    assert!(denies_whole_server(&[]));
    assert!(denies_whole_server(&["read".to_string(), "*".to_string()]));
    assert!(!denies_whole_server(&["read".to_string()]));
}
