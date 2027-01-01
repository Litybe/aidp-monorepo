use super::*;

#[test]
fn test_normalize_run_id_and_workspace() {
    let ws = crate::temp_workspace::TempWorkspace::new("normalize_test");
    let ws_path = ws.path().to_string_lossy().to_string();

    // Create input with workspace path (using backslashes as on Windows)
    let input = format!(
        "Output from {}\\file.txt with run 20260917-121500-a3f1",
        ws_path.replace('/', "\\")
    );

    let normalized = normalize(&input, &ws);

    // Check that run ID and workspace path are replaced
    assert!(normalized.contains("<RUN_ID>"));
    assert!(normalized.contains("<WS>"));
    assert!(!normalized.contains("20260917-121500-a3f1"));
    assert!(!normalized.contains("\\"));
}

#[test]
fn both_separator_spellings_of_the_workspace_are_replaced() {
    let ws = crate::temp_workspace::TempWorkspace::new("normalize_test_spellings");
    let path = ws.path().to_string_lossy().to_string();
    let input = format!("{} {}", path.replace('\\', "/"), path.replace('/', "\\"));

    assert_eq!(normalize(&input, &ws), "<WS> <WS>");
}

#[test]
fn test_normalize_idempotent() {
    let ws1 = crate::temp_workspace::TempWorkspace::new("normalize_test_1");
    let ws2 = crate::temp_workspace::TempWorkspace::new("normalize_test_2");

    // Create inputs with different run IDs and workspace paths
    let input1 = format!(
        "Output from {} with run 20260917-121500-a3f1",
        ws1.path().display()
    );

    let input2 = format!(
        "Output from {} with run 20260918-143021-f8d2",
        ws2.path().display()
    );

    let norm1 = normalize(&input1, &ws1);
    let norm2 = normalize(&input2, &ws2);

    // Both should normalize to the same string since they have the same structure
    assert_eq!(norm1, norm2);
}

#[test]
fn test_normalize_no_backslashes() {
    let ws = crate::temp_workspace::TempWorkspace::new("normalize_test_no_backslash");

    let input = "C:\\some\\path\\file.txt and more\\backslashes";
    let normalized = normalize(input, &ws);

    // All backslashes should be replaced with forward slashes
    assert!(!normalized.contains('\\'));
    assert!(normalized.contains('/'));
}

#[test]
fn test_run_id_matching() {
    // Valid run IDs
    assert_eq!(try_match_run_id(b"20260917-121500-a3f1"), Some(20));
    assert_eq!(try_match_run_id(b"20260917-121500-ABCD"), Some(20));
    assert_eq!(try_match_run_id(b"20260917-121500-0000"), Some(20));

    // Invalid run IDs
    assert_eq!(try_match_run_id(b"20260917-121500-a3f"), None); // Too short
    assert_eq!(try_match_run_id(b"2026091-121500-a3f1"), None); // Only 7 digits
    assert_eq!(try_match_run_id(b"20260917-12150-a3f1"), None); // Only 5 middle digits
    assert_eq!(try_match_run_id(b"20260917-121500-a3fg"), None); // 'g' is not hex
}

#[test]
fn test_try_match_run_id_off_by_one() {
    // Regression test: 19 bytes (just under the 20-byte minimum) should not panic
    // This is exactly 19 bytes: "20260917-121500-a3f" (8 + 1 + 6 + 1 + 3 = 19)
    let nineteen_byte_slice = b"20260917-121500-a3f";
    assert_eq!(nineteen_byte_slice.len(), 19);
    assert_eq!(try_match_run_id(nineteen_byte_slice), None);
}

#[test]
fn test_normalize_utf8_characters() {
    // Regression test: non-ASCII UTF-8 characters should be decoded as full chars,
    // not corrupted by byte-by-byte interpretation
    let ws = crate::temp_workspace::TempWorkspace::new("normalize_utf8_test");

    // Input with non-ASCII UTF-8 characters (accented chars from French)
    let input = "Erreur: fichier non trouvé — café";
    let normalized = normalize(input, &ws);

    // The non-ASCII characters should survive in the output unmangled
    assert!(
        normalized.contains("café"),
        "UTF-8 character 'é' was corrupted"
    );
    assert!(
        normalized.contains("trouvé"),
        "UTF-8 character 'é' in 'trouvé' was corrupted"
    );
    assert!(normalized.contains('—'), "UTF-8 em-dash was corrupted");
}
