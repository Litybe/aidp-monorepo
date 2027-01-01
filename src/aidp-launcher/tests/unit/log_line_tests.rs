use super::LogLine;

#[test]
fn a_line_matches_a_lowercase_needle_whatever_its_case() {
    let line = LogLine::new("[Daemon] Échec".into());
    assert!(line.matches("daemon"));
    assert!(line.matches("échec"));
    assert!(line.matches(""));
    assert!(!line.matches("z"));
    assert_eq!(line.text, "[Daemon] Échec");
}
