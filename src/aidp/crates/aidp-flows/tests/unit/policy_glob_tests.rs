use super::*;

#[test]
fn patterns_match_as_the_policy_reference_says() {
    let cases = [
        ("**", "a/b/c.rs", true),
        ("**", ".claude/approvals.yml", true),
        ("**/*.go", "main.go", true),
        ("**/*.go", "pkg/deep/main.go", true),
        ("**/*.go", "pkg/main.rs", false),
        ("infra/**", "infra/a/b.tf", true),
        ("infra/**", "infra", false),
        ("infra", "infra/a.tf", false),
        ("*.md", "README.md", true),
        ("*.md", "docs/README.md", false),
        ("**/.claude/**", ".claude/skills/a.md", true),
        (
            "**/.claude/**",
            "services/billing/.claude/approvals.yml",
            true,
        ),
        ("src/{a,b}/*.rs", "src/b/lib.rs", true),
        ("src/{a,b}/*.rs", "src/c/lib.rs", false),
        ("file?.txt", "file1.txt", true),
        ("file?.txt", "file.txt", false),
        ("file[ab].txt", "fileb.txt", true),
        ("file[ab].txt", "filec.txt", false),
        ("file[0-9].txt", "file7.txt", true),
        ("release/**", "release/1.2", true),
        ("CODEOWNERS", "CODEOWNERS", true),
    ];
    for (pattern, path, expected) in cases {
        assert_eq!(
            matches_pattern(pattern, path),
            expected,
            "{pattern} on {path}"
        );
    }
}

#[test]
fn a_negated_pattern_takes_files_out_of_the_list() {
    let patterns = vec![".claude/**".to_string(), "!.claude/BIBLE/**".to_string()];
    assert!(matches_any(&patterns, ".claude/approvals.yaml"));
    assert!(!matches_any(&patterns, ".claude/BIBLE/01_canon/index.md"));
    assert!(!matches_any(&patterns, "Assets/Scripts/Player.cs"));
}

#[test]
fn a_list_of_negated_patterns_alone_matches_nothing() {
    assert!(!matches_any(&["!docs/**".to_string()], "src/main.rs"));
}
