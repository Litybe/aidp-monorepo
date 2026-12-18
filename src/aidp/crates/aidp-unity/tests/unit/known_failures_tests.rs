use super::*;

const TEXT: &str = "# header\n\n  Game.A  \n#Game.B\nGame.C\n";
const NAME_A: &str = "Game.A";
const NAME_C: &str = "Game.C";
const NAME_D: &str = "Game.D";
const FILE_NAME: &str = "known.txt";
const MISSING_NAME: &str = "absent.txt";

#[test]
fn parses_non_empty_non_comment_lines() {
    let known = parse_known_failures(TEXT);
    assert_eq!(known.len(), 2);
    assert!(known.contains(NAME_A) && known.contains(NAME_C));
}

#[test]
fn splits_ko_from_known_failures_keeping_order() {
    let known = parse_known_failures(TEXT);
    let failed = vec![NAME_D.to_string(), NAME_C.to_string(), NAME_A.to_string()];
    let (ko, known_failures) = split_known_failures(&failed, &known);
    assert_eq!(ko, vec![NAME_D]);
    assert_eq!(known_failures, vec![NAME_C, NAME_A]);
}

#[test]
fn reads_a_file_and_treats_a_missing_one_as_empty() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(FILE_NAME);
    std::fs::write(&path, TEXT).unwrap();
    assert_eq!(read_known_failures(&path).unwrap().len(), 2);
    assert!(read_known_failures(&dir.path().join(MISSING_NAME))
        .unwrap()
        .is_empty());
}
