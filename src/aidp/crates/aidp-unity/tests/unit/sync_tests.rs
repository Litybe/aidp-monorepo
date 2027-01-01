use super::*;
use crate::models::constants::ready::{COMPILE_REQUESTS_DIR, COMPILE_RESULTS_DIR};
use aidp_testkit::FakeGit;
use aidp_util::join_parts::join_parts;

const BARE: &str = "remote.git";
const ELSEWHERE: &str = "elsewhere";
const MAIN: &str = "main";
const WORK: &str = "work";
const FEATURE: &str = "feat/x";
const CODE: &str = "Assets/a.cs";
const OTHER_CODE: &str = "Assets/b.cs";
const META: &str = "Assets/a.cs.meta";
const EOL_FILE: &str = "Assets/eol.txt";
const SETTINGS_ASSET: &str = "ProjectSettings/Foo.asset";
const RENAMED_CODE: &str = "Assets/c.cs";

fn write(dir: &Path, name: &str, body: &str) {
    let path = dir.join(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, body).unwrap();
}

fn paths(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

struct Fixture {
    root: tempfile::TempDir,
    work: std::path::PathBuf,
    bare: std::path::PathBuf,
    git: FakeGit,
}

impl Fixture {
    fn run(&self, dir: &Path, args: &[&str]) -> String {
        self.git.run(dir, args).unwrap()
    }

    fn current_branch(&self) -> String {
        self.run(&self.work, &GIT_CURRENT_BRANCH)
    }

    /// A commit on top of `main` pushed to `branch`, leaving the checkout and its branches alone.
    fn push_elsewhere(&self, name: &str, body: &str, branch: &str) -> String {
        let other = self.root.path().join(ELSEWHERE);
        let other_text = other.to_str().unwrap();
        self.run(
            &self.work,
            &["worktree", "add", "--detach", other_text, MAIN],
        );
        write(&other, name, body);
        self.run(&other, &["add", "--", name]);
        self.run(&other, &["commit", "-m", branch]);
        let refspec = format!("{PUSH_REFSPEC_PREFIX}{branch}");
        self.run(&other, &["push", "origin", &refspec]);
        let head = self.run(&other, &["rev-parse", "HEAD"]);
        self.run(&self.work, &["worktree", "remove", other_text]);
        head
    }
}

fn fixture() -> Fixture {
    let root = tempfile::tempdir().unwrap();
    let bare = root.path().join(BARE);
    let work = root.path().join(WORK);
    std::fs::create_dir_all(&work).unwrap();
    let git = FakeGit::new();
    git.seed(
        &work,
        Some(&bare),
        MAIN,
        &[
            (CODE, "a\n"),
            (META, "m\n"),
            (OTHER_CODE, "b\n"),
            (EOL_FILE, "x\r\ny\r\n"),
            (SETTINGS_ASSET, "s\n"),
            ("ProjectSettings/sub/Bar.asset", "s\n"),
        ],
    );
    let fixture = Fixture {
        root,
        work,
        bare,
        git,
    };
    fixture.push_elsewhere(OTHER_CODE, "b2\n", FEATURE);
    fixture
}

fn request(fixture: &Fixture, mode: UnitySyncMode, target: Option<&str>) -> UnitySyncRequest {
    let mut request = UnitySyncRequest::new(fixture.work.clone(), mode);
    request.target_ref = target.map(str::to_string);
    request.refresh_timeout_seconds = 5;
    request
}

fn sync(fixture: &Fixture, mode: UnitySyncMode, target: Option<&str>) -> UnitySyncReport {
    let report = sync_project(&fixture.git, &request(fixture, mode, target)).unwrap();
    assert!(
        fixture.git.unsupported().is_empty(),
        "{:?}",
        fixture.git.unsupported()
    );
    report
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
    std::fs::rename(
        fixture.work.join(OTHER_CODE),
        fixture.work.join(RENAMED_CODE),
    )
    .unwrap();
    fixture.run(&fixture.work, &["add", "--", OTHER_CODE, RENAMED_CODE]);
    let mut changed = tracked_changes(&fixture.git, &fixture.work).unwrap();
    changed.sort();
    assert_eq!(changed, paths(&[CODE, RENAMED_CODE]));
}

#[test]
fn eol_only_changes_are_not_real_changes() {
    let fixture = fixture();
    write(&fixture.work, EOL_FILE, "x\ny\n");
    write(&fixture.work, CODE, "changed\n");
    assert_eq!(
        non_eol_changes(&fixture.git, &fixture.work).unwrap(),
        paths(&[CODE])
    );
}

#[test]
fn checkout_mode_puts_the_checkout_on_the_ref_and_discards_noise() {
    let fixture = fixture();
    write(&fixture.work, EOL_FILE, "x\ny\n");
    write(&fixture.work, SETTINGS_ASSET, "edited\n");
    let report = sync(&fixture, UnitySyncMode::Checkout, Some(FEATURE));
    assert!(report.passed, "{:?}", report.error);
    assert_eq!(report.discarded, paths(&[EOL_FILE, SETTINGS_ASSET]));
    assert_eq!(fixture.current_branch(), FEATURE);
    assert_eq!(
        report.head_sha,
        Some(fixture.run(&fixture.work, &["rev-parse", "HEAD"]))
    );
    assert_eq!(report.editor_refresh.status, RefreshStatus::EditorClosed);
}

#[test]
fn restore_mode_gives_the_checkout_back_to_the_base_branch() {
    let fixture = fixture();
    fixture.run(&fixture.work, &["checkout", "-b", FEATURE, "origin/feat/x"]);
    let report = sync(&fixture, UnitySyncMode::Restore, None);
    assert!(report.passed, "{:?}", report.error);
    assert_eq!(fixture.current_branch(), "main");
}

#[test]
fn an_orphan_meta_on_the_base_branch_is_committed_and_pushed() {
    let fixture = fixture();
    write(&fixture.work, META, "guid\n");
    let report = sync(&fixture, UnitySyncMode::Checkout, Some(FEATURE));
    assert!(report.passed, "{:?}", report.error);
    assert_eq!(report.committed_meta, paths(&[META]));
    let pushed = fixture.run(&fixture.bare, &["log", "-1", "--format=%s", MAIN]);
    assert_eq!(pushed, META_COMMIT_MESSAGE);
}

#[test]
fn an_orphan_meta_off_the_base_branch_is_discarded() {
    let fixture = fixture();
    fixture.run(&fixture.work, &["checkout", "-b", FEATURE, "origin/feat/x"]);
    write(&fixture.work, META, "guid\n");
    let report = sync(&fixture, UnitySyncMode::Restore, None);
    assert!(report.passed, "{:?}", report.error);
    assert!(report.committed_meta.is_empty());
    assert_eq!(report.discarded, paths(&[META]));
}

#[test]
fn a_dirty_file_outside_the_list_blocks_without_checkout() {
    let fixture = fixture();
    write(&fixture.work, CODE, "dirty\n");
    let report = sync(&fixture, UnitySyncMode::Checkout, Some(FEATURE));
    assert!(!report.passed);
    assert_eq!(report.blocked, paths(&[CODE]));
    assert!(report.error.is_some());
    assert_eq!(fixture.current_branch(), "main");
    assert_eq!(
        std::fs::read_to_string(fixture.work.join(CODE)).unwrap(),
        "dirty\n"
    );
}

#[test]
fn an_unknown_ref_fails_without_panicking() {
    let fixture = fixture();
    let report = sync(&fixture, UnitySyncMode::Checkout, Some("nope"));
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
            aidp_util::time::iso_millis(Utc::now())
        ),
    );
    let editor = |_: Duration| {
        let results = join_parts(&fixture.work, &COMPILE_RESULTS_DIR);
        std::fs::create_dir_all(&results).unwrap();
        for entry in std::fs::read_dir(join_parts(&fixture.work, &COMPILE_REQUESTS_DIR)).unwrap() {
            std::fs::write(
                results.join(entry.unwrap().file_name()),
                r#"{"ok":false,"errors":[1,2]}"#,
            )
            .unwrap();
        }
    };
    let request = request(&fixture, UnitySyncMode::Restore, None);
    let report = sync_project_pausing(&fixture.git, &request, &editor).unwrap();
    assert!(report.passed, "{:?}", report.error);
    assert_eq!(report.editor_refresh.status, RefreshStatus::CompileErrors);
    assert_eq!(report.editor_refresh.errors, Some(2));
}

#[test]
fn restore_fast_forwards_the_base_branch_to_the_remote() {
    let fixture = fixture();
    let remote_head = fixture.push_elsewhere(CODE, "a2\n", MAIN);
    let report = sync(&fixture, UnitySyncMode::Restore, None);
    assert!(report.passed, "{:?}", report.error);
    assert_eq!(report.head_sha, Some(remote_head));
    assert_eq!(
        std::fs::read_to_string(fixture.work.join(CODE)).unwrap(),
        "a2\n"
    );
}

/// Several merge heads make `git pull --ff-only` fail, so the sync merges `origin/<ref>` itself.
#[test]
fn restore_fast_forwards_despite_several_merge_heads() {
    let fixture = fixture();
    let remote_head = fixture.push_elsewhere(CODE, "a2\n", MAIN);
    for head in ["refs/heads/main", "refs/heads/feat/x"] {
        fixture.run(
            &fixture.work,
            &["config", "--add", "branch.main.merge", head],
        );
    }
    let report = sync(&fixture, UnitySyncMode::Restore, None);
    assert!(report.passed, "{:?}", report.error);
    assert_eq!(report.head_sha, Some(remote_head));
}

#[test]
fn an_editor_silent_for_135_seconds_is_still_asked_to_compile() {
    let fixture = fixture();
    let at = Utc::now() - chrono::TimeDelta::seconds(135);
    write(
        &fixture.work,
        ".aidp/editor/heartbeat.json",
        &format!(
            r#"{{"at":"{}","state":"reloading"}}"#,
            aidp_util::time::iso_millis(at)
        ),
    );
    let editor = |_: Duration| {
        let results = join_parts(&fixture.work, &COMPILE_RESULTS_DIR);
        std::fs::create_dir_all(&results).unwrap();
        for entry in std::fs::read_dir(join_parts(&fixture.work, &COMPILE_REQUESTS_DIR)).unwrap() {
            std::fs::write(results.join(entry.unwrap().file_name()), r#"{"ok":true}"#).unwrap();
        }
    };
    let request = request(&fixture, UnitySyncMode::Restore, None);
    let report = sync_project_pausing(&fixture.git, &request, &editor).unwrap();
    assert_eq!(report.editor_refresh.status, RefreshStatus::Ok);
}
