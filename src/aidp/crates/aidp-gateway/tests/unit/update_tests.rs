use super::*;
use sha2::{Digest, Sha256};
use std::sync::atomic::{AtomicUsize, Ordering};

const BIN_PATH: &str = "bin/aidp.exe";
const BIN_BODY: &[u8] = b"binary";
const NEWER: &str = "9.9.9";
const NEWER_TAG: &str = "v9.9.9";
const OLDER: &str = "0.0.1";

struct FakeSource {
    tag: String,
    corrupt: bool,
    fetches: AtomicUsize,
}

fn fake(tag: &str, corrupt: bool) -> Arc<FakeSource> {
    Arc::new(FakeSource {
        tag: tag.to_string(),
        corrupt,
        fetches: AtomicUsize::new(0),
    })
}

fn write_package(dir: &Path, version: &str, sha: &str, with_file: bool) {
    let manifest = format!(
        r#"{{"version":"{version}","commit":"c","files":[{{"path":"{BIN_PATH}","sha256":"{sha}","size":{}}}]}}"#,
        BIN_BODY.len()
    );
    std::fs::create_dir_all(dir.join("bin")).unwrap();
    std::fs::write(dir.join(MANIFEST_FILE), manifest).unwrap();
    if with_file {
        std::fs::write(dir.join(BIN_PATH), BIN_BODY).unwrap();
    }
}

fn good_sha() -> String {
    format!("{:x}", Sha256::digest(BIN_BODY))
}

impl ReleaseSource for FakeSource {
    fn latest_tag(&self) -> anyhow::Result<String> {
        Ok(self.tag.clone())
    }

    fn fetch(&self, tag: &str, dest: &Path) -> anyhow::Result<()> {
        self.fetches.fetch_add(1, Ordering::SeqCst);
        let sha = if self.corrupt {
            "00".into()
        } else {
            good_sha()
        };
        write_package(dest, tag.trim_start_matches(TAG_PREFIX), &sha, true);
        Ok(())
    }
}

#[test]
fn versions_compare_numerically() {
    assert!(is_newer("1.10.0", "1.9.9"));
    assert!(is_newer("v2.0.0", "1.99.99"));
    assert!(!is_newer("1.2.3", "1.2.3"));
    assert!(!is_newer("1.2.2", "1.2.3"));
    assert!(!is_newer("garbage", "1.2.3"));
    assert_eq!(parse_version("1.2"), None);
    assert_eq!(parse_version("1.2.3.4"), None);
}

#[test]
fn idle_means_nothing_running_or_queued() {
    assert!(is_idle(0, 0));
    assert!(!is_idle(1, 0));
    assert!(!is_idle(0, 2));
}

#[test]
fn verify_accepts_a_matching_package() {
    let dir = tempfile::tempdir().unwrap();
    write_package(dir.path(), NEWER, &good_sha(), true);
    assert_eq!(verify_package(dir.path()).unwrap().version, NEWER);
}

#[test]
fn verify_refuses_a_wrong_sha() {
    let dir = tempfile::tempdir().unwrap();
    write_package(dir.path(), NEWER, "00", true);
    assert!(verify_package(dir.path())
        .unwrap_err()
        .to_string()
        .contains("sha256"));
}

#[test]
fn verify_refuses_a_wrong_size() {
    let dir = tempfile::tempdir().unwrap();
    write_package(dir.path(), NEWER, &good_sha(), true);
    std::fs::write(dir.path().join(BIN_PATH), b"longer binary").unwrap();
    assert!(verify_package(dir.path())
        .unwrap_err()
        .to_string()
        .contains("size"));
}

#[test]
fn verify_refuses_a_missing_file() {
    let dir = tempfile::tempdir().unwrap();
    write_package(dir.path(), NEWER, &good_sha(), false);
    assert!(verify_package(dir.path()).is_err());
}

#[test]
fn verify_refuses_a_path_outside_the_package() {
    let dir = tempfile::tempdir().unwrap();
    let manifest = r#"{"version":"1.0.0","files":[{"path":"../x","sha256":"00","size":0}]}"#;
    std::fs::write(dir.path().join(MANIFEST_FILE), manifest).unwrap();
    assert!(verify_package(dir.path())
        .unwrap_err()
        .to_string()
        .contains(UNSAFE_PATH_MESSAGE));
}

#[test]
fn verify_reads_a_manifest_with_a_bom() {
    let dir = tempfile::tempdir().unwrap();
    write_package(dir.path(), NEWER, &good_sha(), true);
    let path = dir.path().join(MANIFEST_FILE);
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, format!("\u{feff}{text}")).unwrap();
    assert!(verify_package(dir.path()).is_ok());
}

#[test]
fn refresh_downloads_a_newer_release_then_apply_writes_the_request() {
    let state = tempfile::tempdir().unwrap();
    let source = fake(NEWER_TAG, false);
    let updater = Updater::with_current(state.path(), source.clone(), OLDER);
    updater.refresh();
    let status = updater.status(true);
    assert!(status.available);
    assert_eq!(status.latest.as_deref(), Some(NEWER));
    assert_eq!(status.state, UpdateState::Downloaded);
    assert!(status.idle);

    updater.request_apply(UpdateWhen::Idle).unwrap();
    let written: UpdateApplyFile = serde_json::from_str(
        &std::fs::read_to_string(state.path().join(UPDATES_DIR).join(APPLY_FILE)).unwrap(),
    )
    .unwrap();
    assert_eq!(written.version, NEWER);
    assert_eq!(written.when, UpdateWhen::Idle);
    assert!(!written.applying);
    assert!(written.dir.ends_with(NEWER));
    let status = updater.status(false);
    assert_eq!(status.state, UpdateState::Pending);
    assert_eq!(status.pending_when, Some(UpdateWhen::Idle));
}

#[test]
fn apply_marker_from_the_launcher_reads_as_applying() {
    let state = tempfile::tempdir().unwrap();
    let updater = Updater::with_current(state.path(), fake(NEWER_TAG, false), OLDER);
    updater.refresh();
    updater.request_apply(UpdateWhen::Now).unwrap();
    let path = state.path().join(UPDATES_DIR).join(APPLY_FILE);
    let text = std::fs::read_to_string(&path)
        .unwrap()
        .replace("false", "true");
    std::fs::write(&path, text).unwrap();
    assert_eq!(updater.status(false).state, UpdateState::Applying);
}

#[test]
fn a_corrupt_download_ends_in_error_and_leaves_no_folder() {
    let state = tempfile::tempdir().unwrap();
    let updater = Updater::with_current(state.path(), fake(NEWER_TAG, true), OLDER);
    updater.refresh();
    let status = updater.status(true);
    assert_eq!(status.state, UpdateState::Error);
    assert!(status.error.is_some());
    let updates = state.path().join(UPDATES_DIR);
    assert!(!updates.join(NEWER).exists());
    assert!(!updates.join(format!("{NEWER}{TEMP_SUFFIX}")).exists());
    assert!(updater.request_apply(UpdateWhen::Now).is_err());
}

#[test]
fn an_older_or_equal_release_downloads_nothing() {
    let state = tempfile::tempdir().unwrap();
    let source = fake("v1.0.0", false);
    let updater = Updater::with_current(state.path(), source.clone(), "1.0.0");
    updater.refresh();
    let status = updater.status(true);
    assert!(!status.available);
    assert_eq!(status.state, UpdateState::Idle);
    assert_eq!(source.fetches.load(Ordering::SeqCst), 0);
    assert!(updater.request_apply(UpdateWhen::Now).is_err());
}

#[test]
fn a_launcher_failure_shows_as_error_until_a_new_apply() {
    let state = tempfile::tempdir().unwrap();
    let updater = Updater::with_current(state.path(), fake(NEWER_TAG, false), OLDER);
    updater.refresh();
    let failure = UpdateLastError {
        version: NEWER.into(),
        error: "rollback".into(),
    };
    let path = state.path().join(UPDATES_DIR).join(LAST_ERROR_FILE);
    std::fs::write(&path, serde_json::to_vec(&failure).unwrap()).unwrap();
    let status = updater.status(true);
    assert_eq!(status.state, UpdateState::Error);
    assert_eq!(status.error.as_deref(), Some("rollback"));
    updater.request_apply(UpdateWhen::Now).unwrap();
    assert!(!path.exists());
}

fn mark_applying(state: &Path) -> PathBuf {
    let path = state.join(UPDATES_DIR).join(APPLY_FILE);
    let text = std::fs::read_to_string(&path)
        .unwrap()
        .replace("false", "true");
    std::fs::write(&path, text).unwrap();
    path
}

#[test]
fn a_second_apply_is_refused_while_the_launcher_installs() {
    let state = tempfile::tempdir().unwrap();
    let updater = Updater::with_current(state.path(), fake(NEWER_TAG, false), OLDER);
    updater.refresh();
    updater.request_apply(UpdateWhen::Idle).unwrap();
    mark_applying(state.path());
    let error = updater.request_apply(UpdateWhen::Now).unwrap_err();
    assert_eq!(error.to_string(), APPLYING_MESSAGE);
}

#[test]
fn apply_is_refused_during_a_download() {
    let state = tempfile::tempdir().unwrap();
    let updater = Updater::with_current(state.path(), fake(NEWER_TAG, false), OLDER);
    updater.refresh();
    lock(&updater.inner).downloading = true;
    let error = updater.request_apply(UpdateWhen::Now).unwrap_err();
    assert_eq!(error.to_string(), DOWNLOADING_MESSAGE);
}

#[test]
fn a_download_leaves_the_folder_an_apply_file_points_at() {
    let state = tempfile::tempdir().unwrap();
    let source = fake(NEWER_TAG, false);
    let updater = Updater::with_current(state.path(), source.clone(), OLDER);
    updater.refresh();
    updater.request_apply(UpdateWhen::Idle).unwrap();
    let target = state.path().join(UPDATES_DIR).join(NEWER);
    std::fs::write(target.join(BIN_PATH), b"tampered").unwrap();
    updater.refresh();
    assert_eq!(std::fs::read(target.join(BIN_PATH)).unwrap(), b"tampered");
    assert_eq!(source.fetches.load(Ordering::SeqCst), 1);
}

#[test]
fn a_file_outside_the_manifest_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    write_package(dir.path(), NEWER, &good_sha(), true);
    let manifest = verify_package(dir.path()).unwrap();
    assert!(ensure_only_listed(dir.path(), &manifest).is_ok());
    std::fs::write(dir.path().join("bin/extra.exe"), b"x").unwrap();
    let error = ensure_only_listed(dir.path(), &manifest).unwrap_err();
    assert!(error.to_string().contains(UNLISTED_FILE_MESSAGE));
}

struct NoReleaseSource;

impl ReleaseSource for NoReleaseSource {
    fn latest_tag(&self) -> anyhow::Result<String> {
        Err(crate::models::enums::update_error::UpdateError::NoRelease.into())
    }

    fn fetch(&self, _tag: &str, _dest: &Path) -> anyhow::Result<()> {
        unreachable!("nothing to download")
    }
}

#[test]
fn a_repo_without_release_is_calm() {
    let state = tempfile::tempdir().unwrap();
    let updater = Updater::with_current(state.path(), Arc::new(NoReleaseSource), OLDER);
    updater.refresh();
    let status = updater.status(true);
    assert!(!status.available && status.error.is_none() && status.latest.is_none());
    assert!(matches!(status.state, UpdateState::Idle));
}

#[test]
fn busy_is_released_after_a_failed_refresh() {
    let state = tempfile::tempdir().unwrap();
    let updater = Updater::with_current(state.path(), fake(NEWER_TAG, true), OLDER);
    updater.refresh();
    let inner = lock(&updater.inner);
    assert!(!inner.busy && !inner.downloading);
}

#[test]
fn a_running_check_with_no_newer_release_reads_as_downloading() {
    let state = tempfile::tempdir().unwrap();
    let updater = Updater::with_current(state.path(), Arc::new(NoReleaseSource), OLDER);
    lock(&updater.inner).busy = true;
    assert!(matches!(
        updater.status(true).state,
        UpdateState::Downloading
    ));
}
