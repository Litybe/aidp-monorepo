use super::*;
use aidp_gateway::models::LegacyArchiveReport;
use std::path::PathBuf;

const DRY_RUN_HEADER: &str = "dry run, nothing moved";
const NOTHING_TO_ARCHIVE: &str = "nothing to archive";
const VAULT: &str = "vault";
const STATE_DIR: &str = "state";

fn empty_report(applied: bool) -> LegacyArchiveReport {
    LegacyArchiveReport {
        applied,
        force: false,
        vault_root: PathBuf::from(VAULT),
        state_dir: PathBuf::from(STATE_DIR),
        created_at: String::new(),
        archive_dir: None,
        complete: true,
        totals: Vec::new(),
        total_size: 0,
        entries: Vec::new(),
        kept: Vec::new(),
        blocked: Vec::new(),
        errors: Vec::new(),
        listed: Vec::new(),
    }
}

#[test]
fn a_dry_run_header_says_dry_run() {
    let text = render_archive_text(&empty_report(false), false);

    assert!(text.contains(DRY_RUN_HEADER), "{text}");
    assert!(text.contains(NOTHING_TO_ARCHIVE), "{text}");
}

#[test]
fn an_apply_with_nothing_to_move_never_says_dry_run() {
    let text = render_archive_text(&empty_report(false), true);

    assert!(!text.contains("dry run"), "{text}");
    assert!(text.contains("applied, nothing moved"), "{text}");
    assert!(text.contains(NOTHING_TO_ARCHIVE), "{text}");
}

#[test]
fn an_apply_that_moved_files_says_applied() {
    let text = render_archive_text(&empty_report(true), true);

    assert!(!text.contains("dry run"), "{text}");
    assert!(text.contains(": applied"), "{text}");
}
