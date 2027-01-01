use super::sanitize_filename;

#[test]
fn upload_names_cannot_traverse() {
    assert_eq!(sanitize_filename("../../etc/passwd"), "passwd");
    assert_eq!(sanitize_filename("..\\x\\a:b.txt"), "a_b.txt");
    assert_eq!(sanitize_filename(".."), "file");
    assert_eq!(sanitize_filename("ok.png"), "ok.png");
}
