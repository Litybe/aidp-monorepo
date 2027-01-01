use super::*;

#[test]
fn the_code_reads_back() {
    for code in [0, 1, 2, 127, 255] {
        assert_eq!(exit_status(code).code(), Some(code));
    }
    assert!(exit_status(0).success());
    assert!(!exit_status(1).success());
}
