use super::*;
use aidp_testkit::temp_workspace::TempWorkspace;

const CORRUPT_DOCUMENT: &str = "{ \"o/r#1\": broken";
const MARK_KEY: &str = "o/r#1";

#[test]
fn a_corrupt_marks_file_is_never_overwritten_and_is_reported() {
    let workspace = TempWorkspace::new("pr-marks-corrupt");
    let dir = workspace.path();
    let file = dir.join(MARKS_FILE);
    std::fs::write(&file, CORRUPT_DOCUMENT).unwrap();
    let marks = PrMarks::new(dir);
    assert!(marks.update(MARK_KEY, |_| {}).is_err());
    assert_eq!(std::fs::read(&file).unwrap(), CORRUPT_DOCUMENT.as_bytes());
    let files: Vec<String> = crate::unreadable_documents::unreadable_documents(dir)
        .into_iter()
        .map(|document| document.file)
        .collect();
    assert_eq!(files, vec![MARKS_FILE.to_string()]);
}
