use super::{checkout_args, parse_branches};

#[test]
fn a_branch_keeps_its_remote_and_a_name_containing_head() {
    let remotes = ["origin".to_string(), "upstream".to_string()];
    let raw = "main\nfix/HEADER\norigin\norigin/HEAD\norigin/main\nupstream/feature\nupstream/main";
    let found = parse_branches(raw, &remotes);
    let names: Vec<&str> = found.iter().map(|b| b.name.as_str()).collect();
    assert_eq!(names, ["feature", "fix/HEADER", "main"]);
    assert_eq!(
        checkout_args(&found[0]),
        ["checkout", "-t", "upstream/feature"]
    );
    assert_eq!(checkout_args(&found[2]), ["checkout", "main"]);
    assert_eq!(found[2].remote.as_deref(), Some("origin"));
}
