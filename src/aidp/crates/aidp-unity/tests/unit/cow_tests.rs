use super::*;
use aidp_core::process_runner::{ProcessRunner, ProcessSpec, SpawnedChild};
use std::collections::VecDeque;
use std::io;
use std::process::{ExitStatus, Output};
use std::sync::Mutex;
use tempfile::tempdir;

struct QueueRunner {
    replies: Mutex<VecDeque<(i32, String, String)>>,
    calls: Mutex<Vec<ProcessSpec>>,
}

impl QueueRunner {
    fn new(replies: Vec<(i32, &str, &str)>) -> Self {
        Self {
            replies: Mutex::new(
                replies
                    .into_iter()
                    .map(|(code, out, err)| (code, out.to_string(), err.to_string()))
                    .collect(),
            ),
            calls: Mutex::new(Vec::new()),
        }
    }

    fn programs(&self) -> Vec<String> {
        self.calls
            .lock()
            .expect("lock")
            .iter()
            .map(|spec| spec.program.clone())
            .collect()
    }
}

impl ProcessRunner for QueueRunner {
    fn output(&self, spec: &ProcessSpec) -> io::Result<Output> {
        self.calls.lock().expect("lock").push(spec.clone());
        let (code, stdout, stderr) = self.replies.lock().expect("lock").pop_front().unwrap_or((
            1,
            String::new(),
            "unexpected call".to_string(),
        ));
        #[cfg(unix)]
        let status = {
            use std::os::unix::process::ExitStatusExt;
            ExitStatus::from_raw(code << 8)
        };
        #[cfg(windows)]
        let status = {
            use std::os::windows::process::ExitStatusExt;
            ExitStatus::from_raw(code as u32)
        };
        Ok(Output {
            status,
            stdout: stdout.into_bytes(),
            stderr: stderr.into_bytes(),
        })
    }

    fn spawn(&self, _spec: &ProcessSpec) -> io::Result<Box<dyn SpawnedChild>> {
        Err(io::Error::other("spawn unused"))
    }
}

fn create_unity_project(root: &Path, with_library: bool) {
    fs::create_dir_all(root.join("ProjectSettings")).expect("mkdir");
    fs::write(
        root.join("ProjectSettings/ProjectVersion.txt"),
        "m_EditorVersion: 6000.0.1f1\n",
    )
    .expect("write version");
    if with_library {
        let library = root.join(LIBRARY_DIR);
        fs::create_dir_all(&library).expect("mkdir lib");
        fs::write(library.join("ArtifactDB"), vec![1u8; 1024]).expect("write db");
    }
}

#[test]
fn robocopy_exit_codes_follow_success_range() {
    for code in 0..=7 {
        assert!(is_robocopy_success(code));
    }
    assert!(!is_robocopy_success(8));
    assert!(!is_robocopy_success(16));
    assert!(!is_robocopy_success(-1));
}

#[test]
fn golden_meta_round_trips() {
    let meta = CowGoldenMeta {
        commit: Some("abc123".to_string()),
        unity_version: Some("6000.0.1f1".to_string()),
        source: Some("W:/game".to_string()),
        created_at: Some("2026-01-01T00:00:00Z".to_string()),
        files: 42,
        bytes: 99_999,
    };
    let formatted = format_golden_meta(&meta);
    let parsed = parse_golden_meta(&formatted);
    assert_eq!(parsed, meta);
}

#[test]
fn golden_root_prefers_explicit_override() {
    let git_dir = Path::new("W:/repo/.git");
    let custom = Path::new("D:/cache");
    assert_eq!(
        golden_root(git_dir, Some(custom)),
        custom.join(GOLDEN_SUBDIR)
    );
}

#[test]
fn parse_robocopy_filters_by_size_and_limit() {
    let stdout = concat!(
        "\t  New File  \t\t   131072\tW:\\proj\\Library\\BigOne.db\n",
        "\t  New File  \t\t   1024\tW:\\proj\\Library\\Small.db\n",
        "\t  New File  \t\t   262144\tW:\\proj\\Library\\BigTwo.db\n",
        "\t  New Dir   \t\t        0\tW:\\proj\\Library\\Dir\\\n"
    );
    let files = parse_robocopy_files(stdout);
    let all = clone_sample(&files, MIN_CLONE_CHECK_BYTES, 10);
    assert_eq!(
        all,
        vec![
            PathBuf::from("W:\\proj\\Library\\BigOne.db"),
            PathBuf::from("W:\\proj\\Library\\BigTwo.db"),
        ]
    );
    let limited = clone_sample(&files, MIN_CLONE_CHECK_BYTES, 1);
    assert_eq!(limited.len(), 1);
}

#[test]
fn parse_fsutil_refcount_handles_ref_and_refs_shared() {
    assert_eq!(parse_fsutil_refcount("VCN: 0x0 LCN: 0x10 Ref: 3"), Some(3));
    assert_eq!(parse_fsutil_refcount("refs_shared: 0x0a"), Some(10));
    assert_eq!(parse_fsutil_refcount("refs_shared = 7"), Some(7));
    assert_eq!(parse_fsutil_refcount("no refcount here"), None);
    assert_eq!(refs_headroom(100), REFS_MAX - 100);
    assert_eq!(refs_headroom(REFS_MAX + 5), 0);
}

#[test]
fn interlock_and_foreign_build_state_detect_markers() {
    let dir = tempdir().expect("tempdir");
    assert_eq!(
        check_editor_interlock(dir.path()),
        CowInterlockStatus::Unavailable
    );
    create_unity_project(dir.path(), true);
    assert_eq!(
        check_editor_interlock(dir.path()),
        CowInterlockStatus::Closed
    );
    assert!(detect_foreign_build_state(dir.path()).is_empty());
    fs::create_dir_all(dir.path().join("Temp")).expect("mkdir temp");
    fs::write(dir.path().join("Temp/UnityLockfile"), b"lock").expect("write lock");
    assert_eq!(
        detect_foreign_build_state(dir.path()),
        vec!["Temp/UnityLockfile".to_string()]
    );
}

#[test]
fn cow_probe_passes_with_refcount_two_and_cleans_up() {
    let dir = tempdir().expect("tempdir");
    let runner = QueueRunner::new(vec![(1, "copied", ""), (0, "Ref: 2", "")]);
    let report = cow_probe(&runner, dir.path());
    assert!(report.ok);
    assert_eq!(report.refcount, Some(2));
    let remaining: Vec<_> = fs::read_dir(dir.path()).expect("readdir").collect();
    assert!(remaining.is_empty());
}

#[test]
fn seed_writes_golden_index_and_meta_last_and_refuses_copy_fallback() {
    let dir = tempdir().expect("tempdir");
    let project = dir.path().join("proj");
    let cache = dir.path().join("cache");
    create_unity_project(&project, true);
    let robo_out = "\t  New File  \t\t   131072\tW:\\cache\\golden.new\\ArtifactDB\n";
    let ok_runner = QueueRunner::new(vec![(1, robo_out, ""), (0, "Ref: 2", "")]);
    let report = seed(&ok_runner, &project, &cache, Some(&cache), false).expect("seed ok");
    assert!(report.ok);
    assert_eq!(report.max_refcount, 2);
    assert!(cache.join(GOLDEN_INDEX_FILE).is_file());
    assert!(cache.join(GOLDEN_SUBDIR).join(GOLDEN_META_FILE).is_file());
    assert_eq!(ok_runner.programs(), vec!["robocopy", "fsutil", "git"]);

    let bad_runner = QueueRunner::new(vec![(1, robo_out, ""), (0, "Ref: 1", "")]);
    let err = seed(&bad_runner, &project, &cache, Some(&cache), true).unwrap_err();
    assert!(matches!(err, UnityError::CowCloneCopied { .. }));
}

#[test]
fn hydrate_is_idempotent_and_writes_marker_when_hydrating() {
    let dir = tempdir().expect("tempdir");
    let worktree = dir.path().join("wt");
    let cache = dir.path().join("cache");
    create_unity_project(&worktree, false);
    let golden = cache.join(GOLDEN_SUBDIR);
    fs::create_dir_all(&golden).expect("mkdir golden");
    fs::write(golden.join(GOLDEN_META_FILE), "files=1\nbytes=131072\n").expect("write meta");

    let robo_out = "\t  New File  \t\t   131072\tW:\\wt\\Library.uwt-new\\ArtifactDB\n";
    let runner = QueueRunner::new(vec![(1, robo_out, ""), (0, "refs_shared: 0x3", "")]);
    let report = hydrate(&runner, &worktree, &cache, Some(&cache), false).expect("hydrate");
    assert_eq!(report.action, CowHydrateAction::Hydrated);
    assert_eq!(report.max_refcount, 3);
    assert!(worktree.join(LIBRARY_DIR).is_dir());
    assert!(worktree.join(HYDRATION_MARKER).is_file());

    let noop_runner = QueueRunner::new(vec![]);
    let kept = hydrate(&noop_runner, &worktree, &cache, Some(&cache), false).expect("kept");
    assert_eq!(kept.action, CowHydrateAction::Kept);
    assert!(noop_runner.programs().is_empty());
}

#[test]
fn seed_records_every_copied_file_its_bytes_and_the_commit() {
    let dir = tempdir().expect("tempdir");
    let project = dir.path().join("proj");
    let cache = dir.path().join("cache");
    create_unity_project(&project, true);
    let robo_out = concat!(
        "\t  New File  \t\t   131072\tW:\\cache\\golden.new\\ArtifactDB\n",
        "\t  New File  \t\t   1024\tW:\\cache\\golden.new\\Small\n"
    );
    let runner = QueueRunner::new(vec![
        (1, robo_out, ""),
        (0, "Ref: 2", ""),
        (0, "abc123\n", ""),
    ]);

    let report = seed(&runner, &project, &cache, Some(&cache), false).expect("seed ok");

    assert_eq!(report.files_copied, 2);
    assert_eq!(report.sampled_files, 1);
    assert_eq!(report.meta.files, 2);
    assert_eq!(report.meta.bytes, 132_096);
    assert_eq!(report.meta.commit.as_deref(), Some("abc123"));
}

#[test]
fn seed_refuses_a_clone_it_cannot_verify() {
    let dir = tempdir().expect("tempdir");
    let project = dir.path().join("proj");
    let cache = dir.path().join("cache");
    create_unity_project(&project, true);
    let robo_out = "\t  New File  \t\t   1024\tW:\\cache\\golden.new\\Small\n";
    let runner = QueueRunner::new(vec![(1, robo_out, "")]);

    let err = seed(&runner, &project, &cache, Some(&cache), false).unwrap_err();

    assert!(matches!(err, UnityError::CowUnverified { .. }), "{err:?}");
    assert!(!cache.join(GOLDEN_SUBDIR).exists());
}
