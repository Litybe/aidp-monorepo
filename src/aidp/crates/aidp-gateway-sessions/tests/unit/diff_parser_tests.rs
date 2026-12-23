use super::*;

const SAMPLE_PATCH: &str = concat!(
    "diff --git a/src/a.rs b/src/a.rs\n",
    "index 111..222 100644\n",
    "--- a/src/a.rs\n",
    "+++ b/src/a.rs\n",
    "@@ -10,3 +10,4 @@ fn demo()\n",
    " let x = 1;\n",
    "-let y = 2;\n",
    "+let y = 3;\n",
    "+let z = 4;\n",
    " return x + y;\n",
    "\\ No newline at end of file\n"
);

#[test]
fn parses_hunk_header_with_and_without_counts() {
    assert_eq!(
        parse_hunk_header("@@ -10,3 +10,4 @@ fn demo()"),
        Some((10, 3, 10, 4))
    );
    assert_eq!(parse_hunk_header("@@ -1 +1 @@"), Some((1, 1, 1, 1)));
    assert_eq!(parse_hunk_header("not a hunk"), None);
}

#[test]
fn parses_unified_diff_lines_and_numbers() {
    let hunks = parse_unified_diff(SAMPLE_PATCH);
    assert_eq!(hunks.len(), 1);
    let hunk = &hunks[0];
    assert_eq!(hunk.old_start, 10);
    assert_eq!(hunk.new_start, 10);
    assert_eq!(hunk.lines.len(), 6);
    assert_eq!(hunk.lines[0].kind, DiffLineKind::Context);
    assert_eq!(hunk.lines[0].old_line, Some(10));
    assert_eq!(hunk.lines[0].new_line, Some(10));
    assert_eq!(hunk.lines[1].kind, DiffLineKind::Del);
    assert_eq!(hunk.lines[1].old_line, Some(11));
    assert_eq!(hunk.lines[1].new_line, None);
    assert_eq!(hunk.lines[2].kind, DiffLineKind::Add);
    assert_eq!(hunk.lines[2].old_line, None);
    assert_eq!(hunk.lines[2].new_line, Some(11));
    assert_eq!(hunk.lines[3].new_line, Some(12));
    assert_eq!(hunk.lines[4].old_line, Some(12));
    assert_eq!(hunk.lines[4].new_line, Some(13));
    assert_eq!(hunk.lines[5].kind, DiffLineKind::Note);
}

#[test]
fn detects_binary_paths_case_insensitively() {
    assert!(is_binary_path("Assets/Hero.PNG"));
    assert!(is_binary_path("sprites/hero.aseprite"));
    assert!(!is_binary_path("Assets/Scripts/WallJump.cs"));
    assert!(!is_binary_path("Makefile"));
}

#[test]
fn detects_binary_patch_markers() {
    assert!(is_binary_patch(
        "Binary files a/foo.wasm and b/foo.wasm differ\n"
    ));
    assert!(is_binary_patch("GIT binary patch\nliteral 12\n"));
    assert!(!is_binary_patch(SAMPLE_PATCH));
}
