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
    use crate::{models::process::ScriptedOutput, process_runner::ScriptedProcessRunner};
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

#[test]
fn validate_base_sha_refuses_non_hex() {
    for bad in ["--output=x", "HEAD", ""] {
        let err = super::validate_base_sha(bad).unwrap_err();
        assert!(err.contains(&format!("{bad:?}")), "{err}");
    }
    assert!(super::validate_base_sha("abcdef1").is_ok());
    assert!(super::validate_base_sha(&"a1".repeat(20)).is_ok());
}

#[test]
fn changed_refuses_option_like_base() {
    let started = |_: &std::path::Path, _: &[&str]| -> Result<String, super::ToolError> {
        panic!("git must not run")
    };
    assert!(super::changed_with(std::path::Path::new("."), "--output=x", started).is_err());
}

/// A wholly untracked folder is listed file by file, as the committed diff lists it once the files are committed.
#[test]
fn changed_lists_the_files_of_an_untracked_folder() {
    fn capture(_: &std::path::Path, args: &[&str]) -> Result<String, super::ToolError> {
        Ok(match args.first() {
            Some(&"status") if args.contains(&"--untracked-files=all") => {
                "?? feature/a.cs\0?? feature/été.cs\0".to_string()
            }
            Some(&"status") => "?? feature/\0".to_string(),
            _ => String::new(),
        })
    }
    let changed = super::changed_with(std::path::Path::new("."), "abcdef1", capture).unwrap();
    assert_eq!(
        changed,
        vec!["feature/a.cs".to_string(), "feature/été.cs".to_string()]
    );
}
