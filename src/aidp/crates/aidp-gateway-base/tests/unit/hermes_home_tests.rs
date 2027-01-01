use super::*;
use aidp_testkit::temp_workspace::TempWorkspace;
use aidp_util::names::HERMES_APP_DIR as HERMES_DIR;
use aidp_util::paths::HERMES_HOME_DIR;
use std::fs;

fn write_rel(base: &Path, relative: &Path) {
    let full = base.join(relative);
    fs::create_dir_all(full.parent().unwrap()).unwrap();
    fs::write(full, "x").unwrap();
}

#[test]
fn hermes_home_takes_precedence_over_local_and_home() {
    let ws = TempWorkspace::new("hermes-home-precedence");
    let explicit = ws.child("explicit");
    let local = ws.child("local");
    let home = ws.child("home");
    let rel = Path::new("cron").join("jobs.json");

    write_rel(&home.join(HERMES_HOME_DIR), &rel);
    assert_eq!(
        find_file_in(None, None, Some(&home), &rel),
        Some(home.join(HERMES_HOME_DIR).join(&rel))
    );

    write_rel(&local.join(HERMES_DIR), &rel);
    assert_eq!(
        find_file_in(None, Some(&local), Some(&home), &rel),
        Some(local.join(HERMES_DIR).join(&rel))
    );

    write_rel(&explicit, &rel);
    assert_eq!(
        find_file_in(Some(&explicit), Some(&local), Some(&home), &rel),
        Some(explicit.join(&rel))
    );

    assert_eq!(
        find_file_in(Some(Path::new("")), Some(&local), Some(&home), &rel),
        Some(local.join(HERMES_DIR).join(&rel))
    );
}

#[test]
fn returns_none_when_no_layout_contains_file() {
    let ws = TempWorkspace::new("hermes-home-missing");
    let rel = Path::new("scripts").join("model_bump.py");
    assert_eq!(
        find_file_in(Some(ws.path()), Some(ws.path()), Some(ws.path()), &rel),
        None
    );
}
