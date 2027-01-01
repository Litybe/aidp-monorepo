use super::*;

#[test]
fn recording_git_counts_each_method_independently() {
    let git = RecordingGit::new();
    let ws = Path::new(".");
    let _ = git.head(ws);
    let _ = git.head(ws);
    let _ = git.branch(ws);
    assert_eq!(git.calls.head.load(Ordering::SeqCst), 2);
    assert_eq!(git.calls.branch.load(Ordering::SeqCst), 1);
    assert_eq!(git.calls.log.load(Ordering::SeqCst), 0);
}

#[test]
fn recording_git_returns_canned_values() {
    let mut git = RecordingGit::new();
    git.head_value = Some("cafebabe".to_string());
    git.branch_value = Some("main".to_string());
    assert_eq!(git.head(Path::new(".")), Some("cafebabe".to_string()));
    assert_eq!(git.branch(Path::new(".")), Some("main".to_string()));
}

#[test]
fn a_porcelain_rename_carries_its_origin_and_paths_stay_as_written() {
    let entry = |code: &str, path: &str, orig: Option<&str>| PorcelainEntry {
        code: code.to_string(),
        path: path.to_string(),
        orig_path: orig.map(str::to_string),
    };
    assert_eq!(
        parse_porcelain_z("R  new.txt\0old.txt\0?? été \"x\".meta\0 M a -> b.cs\0ab\0"),
        [
            entry("R ", "new.txt", Some("old.txt")),
            entry("??", "été \"x\".meta", None),
            entry(" M", "a -> b.cs", None),
        ]
    );
}

#[test]
fn a_detached_head_is_no_branch_but_the_port_still_says_head() {
    use crate::process_runner::{ScriptedOutput, ScriptedProcessRunner};
    let detached = || {
        ScriptedProcessRunner::new().with_output(ScriptedOutput {
            status_code: 0,
            stdout: "HEAD\n".into(),
            stderr: "".into(),
        })
    };
    let runner = detached();
    let git = ToolClient::git(&runner, Path::new("."));
    assert_eq!(current_branch(&git).unwrap(), None);
    let runner = detached();
    assert_eq!(
        GitRunner(&runner).branch(Path::new(".")),
        Some("HEAD".to_string())
    );
}
