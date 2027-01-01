use super::*;

const INSIDE: &str = "inside.txt";
const OUTSIDE: &str = "outside.txt";
const ROOT: &str = "root";

#[test]
fn only_a_regular_file_under_the_root_is_served() {
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path().join(ROOT);
    std::fs::create_dir(&root).unwrap();
    std::fs::write(root.join(INSIDE), "").unwrap();
    std::fs::write(folder.path().join(OUTSIDE), "").unwrap();
    let served = root.join(INSIDE).canonicalize().unwrap();
    for follow_links in [true, false] {
        assert_eq!(
            confined_file(&root, &root.join(INSIDE), follow_links),
            Some(served.clone())
        );
        let escaping = root.join("..").join(OUTSIDE);
        assert_eq!(confined_file(&root, &escaping, follow_links), None);
        assert_eq!(confined_file(&root, &root, follow_links), None);
    }
}
