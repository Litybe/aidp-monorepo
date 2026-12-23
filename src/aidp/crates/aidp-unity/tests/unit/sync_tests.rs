use super::*;
use std::process::Command;

const BARE: &str = "remote.git";
const SEED: &str = "seed";
const WORK: &str = "work";
const FEATURE: &str = "feat/x";
const CODE: &str = "Assets/a.cs";
const OTHER_CODE: &str = "Assets/b.cs";
const META: &str = "Assets/a.cs.meta";
const EOL_FILE: &str = "Assets/eol.txt";
const EDITOR_POLLS: u32 = 6000;

fn run(dir: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args([
            "-c",
            "core.autocrlf=false",
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
        ])
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).trim().to_string()
}

fn write(dir: &Path, name: &str, body: &str) {
    let path = dir.join(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, body).unwrap();
}

fn paths(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

struct Fixture {
    _root: tempfile::TempDir,
    work: std::path::PathBuf,
    bare: std::path::PathBuf,
}

fn fixture() -> Fixture {
    let root = tempfile::tempdir().unwrap();
    let bare = root.path().join(BARE);
    let seed = root.path().join(SEED);
    std::fs::create_dir_all(&bare).unwrap();
    std::fs::create_dir_all(&seed).unwrap();
    run(&bare, &["init", "--bare", "-b", "main"]);
    run(&seed, &["init", "-b", "main"]);
    write(&seed, CODE, "a\n");
    write(&seed, META, "m\n");
    write(&seed, OTHER_CODE, "b\n");
    write(&seed, EOL_FILE, "x\r\ny\r\n");
    write(&seed, "ProjectSettings/Foo.asset", "s\n");
    write(&seed, "ProjectSettings/sub/Bar.asset", "s\n");
    run(&seed, &["add", "."]);
    run(&seed, &["commit", "-m", "init"]);
    run(&seed, &["remote", "add", "origin", bare.to_str().unwrap()]);
    run(&seed, &["push", "origin", "main"]);
    run(&seed, &["checkout", "-b", FEATURE]);
    write(&seed, OTHER_CODE, "b2\n");
    run(&seed, &["commit", "-am", "feature"]);
    run(&seed, &["push", "origin", FEATURE]);
    let work = root.path().join(WORK);
    run(root.path(), &["clone", bare.to_str().unwrap(), WORK]);
    run(&work, &["config", "user.name", "t"]);
    run(&work, &["config", "user.email", "t@t"]);
    Fixture {
        _root: root,
        work,
        bare,
    }
}

fn request(fixture: &Fixture, mode: UnitySyncMode, target: Option<&str>) -> UnitySyncRequest {
    let mut request = UnitySyncRequest::new(fixture.work.clone(), mode);
    request.target_ref = target.map(str::to_string);
    request.refresh_timeout_seconds = 5;
    request
}

#[test]
fn classification_sorts_noise_metas_eol_only_and_the_rest() {
    let changed = paths(&[
        NEVER_COMMIT,
        PACKAGES_LOCK,
        "ProjectSettings/Foo.asset",
        "ProjectSettings/sub/Bar.asset",
        "Assets/orphan.cs.meta",
        META,
        CODE,
        EOL_FILE,
        OTHER_CODE,
    ]);
    let real = paths(&[
        "ProjectSettings/sub/Bar.asset",
        "Assets/orphan.cs.meta",
        META,
        CODE,
        OTHER_CODE,
    ]);
    let classes = classify_changes(&changed, &real);
    assert_eq!(
        classes.discard,
        paths(&[
            NEVER_COMMIT,
            PACKAGES_LOCK,
            "ProjectSettings/Foo.asset",
            EOL_FILE
        ])
    );
    assert_eq!(classes.metas, paths(&["Assets/orphan.cs.meta"]));
    assert_eq!(
        classes.other,
        paths(&["ProjectSettings/sub/Bar.asset", META, CODE, OTHER_CODE])
    );
}

#[test]
fn tracked_changes_skip_untracked_and_follow_renames() {
    let fixture = fixture();
    write(&fixture.work, "Assets/new.cs", "n\n");
    write(&fixture.work, CODE, "changed\n");
    run(&fixture.work, &["mv", OTHER_CODE, "Assets/c.cs"]);
    let mut changed = tracked_changes(&fixture.work).unwrap();
    changed.sort();
    assert_eq!(changed, paths(&[CODE, "Assets/c.cs"]));
}

#[test]
fn eol_only_changes_are_not_real_changes() {
    let fixture = fixture();
    write(&fixture.work, EOL_FILE, "x\ny\n");
    write(&fixture.work, CODE, "changed\n");
    assert_eq!(non_eol_changes(&fixture.work).unwrap(), paths(&[CODE]));
}

#[test]
fn checkout_mode_puts_the_checkout_on_the_ref_and_discards_noise() {
    let fixture = fixture();
    write(&fixture.work, EOL_FILE, "x\ny\n");
    write(&fixture.work, "ProjectSettings/Foo.asset", "edited\n");
    let report = sync_project(&request(&fixture, UnitySyncMode::Checkout, Some(FEATURE))).unwrap();
    assert!(report.passed, "{:?}", report.error);
    assert_eq!(
        report.discarded,
        paths(&[EOL_FILE, "ProjectSettings/Foo.asset"])
    );
    assert_eq!(run(&fixture.work, &["branch", "--show-current"]), FEATURE);
    assert_eq!(
        report.head_sha,
        Some(run(&fixture.work, &["rev-parse", "HEAD"]))
    );
    assert_eq!(report.editor_refresh.status, REFRESH_EDITOR_CLOSED);
}

#[test]
fn restore_mode_gives_the_checkout_back_to_the_base_branch() {
    let fixture = fixture();
    run(&fixture.work, &["checkout", FEATURE]);
    let report = sync_project(&request(&fixture, UnitySyncMode::Restore, None)).unwrap();
    assert!(report.passed, "{:?}", report.error);
    assert_eq!(run(&fixture.work, &["branch", "--show-current"]), "main");
}

#[test]
fn an_orphan_meta_on_the_base_branch_is_committed_and_pushed() {
    let fixture = fixture();
    write(&fixture.work, META, "guid\n");
    let report = sync_project(&request(&fixture, UnitySyncMode::Checkout, Some(FEATURE))).unwrap();
    assert!(report.passed, "{:?}", report.error);
    assert_eq!(report.committed_meta, paths(&[META]));
    let pushed = run(&fixture.bare, &["log", "-1", "--format=%s", "main"]);
    assert_eq!(pushed, META_COMMIT_MESSAGE);
}

#[test]
fn an_orphan_meta_off_the_base_branch_is_discarded() {
    let fixture = fixture();
    run(&fixture.work, &["checkout", FEATURE]);
    write(&fixture.work, META, "guid\n");
    let report = sync_project(&request(&fixture, UnitySyncMode::Restore, None)).unwrap();
    assert!(report.passed, "{:?}", report.error);
    assert!(report.committed_meta.is_empty());
    assert_eq!(report.discarded, paths(&[META]));
}

#[test]
fn a_dirty_file_outside_the_list_blocks_without_checkout() {
    let fixture = fixture();
    write(&fixture.work, CODE, "dirty\n");
    let report = sync_project(&request(&fixture, UnitySyncMode::Checkout, Some(FEATURE))).unwrap();
    assert!(!report.passed);
    assert_eq!(report.blocked, paths(&[CODE]));
    assert!(report.error.is_some());
    assert_eq!(run(&fixture.work, &["branch", "--show-current"]), "main");
    assert_eq!(
        std::fs::read_to_string(fixture.work.join(CODE)).unwrap(),
        "dirty\n"
    );
}

#[test]
fn an_unknown_ref_fails_without_panicking() {
    let fixture = fixture();
    let report = sync_project(&request(&fixture, UnitySyncMode::Checkout, Some("nope"))).unwrap();
    assert!(!report.passed);
    assert!(report.error.is_some());
    assert!(report.head_sha.is_some());
}

#[test]
fn a_live_editor_compiles_and_a_red_compile_does_not_fail_the_sync() {
    let fixture = fixture();
    write(
        &fixture.work,
        ".aidp/editor/heartbeat.json",
        &format!(
            r#"{{"at":"{}","state":"idle","staleAfterSeconds":60}}"#,
            Utc::now().to_rfc3339()
        ),
    );
    let project = fixture.work.clone();
    let handle = std::thread::spawn(move || {
        let requests = join_parts(&project, &COMPILE_REQUESTS_DIR);
        let results = join_parts(&project, &COMPILE_RESULTS_DIR);
        for _ in 0..EDITOR_POLLS {
            if let Ok(entries) = std::fs::read_dir(&requests) {
                let is_request = |entry: &std::fs::DirEntry| {
                    entry
                        .path()
                        .extension()
                        .is_some_and(|ext| ext == JSON_EXTENSION)
                };
                if let Some(entry) = entries.flatten().find(is_request) {
                    std::fs::create_dir_all(&results).unwrap();
                    std::fs::write(
                        results.join(entry.file_name()),
                        r#"{"ok":false,"errors":[1,2]}"#,
                    )
                    .unwrap();
                    return;
                }
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    });
    let report = sync_project(&request(&fixture, UnitySyncMode::Restore, None)).unwrap();
    handle.join().unwrap();
    assert!(report.passed, "{:?}", report.error);
    assert_eq!(report.editor_refresh.status, REFRESH_COMPILE_ERRORS);
    assert_eq!(report.editor_refresh.errors, Some(2));
}

#[test]
fn restore_fast_forwards_despite_several_merge_heads() {
    let fixture = fixture();
    let seed = fixture._root.path().join(SEED);
    run(&seed, &["checkout", "main"]);
    write(&seed, CODE, "a2\n");
    run(&seed, &["commit", "-am", "advance"]);
    run(&seed, &["push", "origin", "main"]);
    let remote_head = run(&seed, &["rev-parse", "HEAD"]);
    run(
        &fixture.work,
        &["config", "--add", "branch.main.merge", "refs/heads/feat/x"],
    );
    let report = sync_project(&request(&fixture, UnitySyncMode::Restore, None)).unwrap();
    assert!(report.passed, "{:?}", report.error);
    assert_eq!(report.head_sha, Some(remote_head));
}
