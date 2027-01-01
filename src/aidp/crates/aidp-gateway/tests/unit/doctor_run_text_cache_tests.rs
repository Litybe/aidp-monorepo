use super::*;
use aidp_testkit::temp_workspace::TempWorkspace;
use std::cell::Cell;
use std::fs;

fn read_stage_files(run_dir: &std::path::Path) -> String {
    let mut text = String::new();
    for stage in fs::read_dir(run_dir).into_iter().flatten().flatten() {
        for file in fs::read_dir(stage.path()).into_iter().flatten().flatten() {
            text.push_str(&fs::read_to_string(file.path()).unwrap_or_default());
        }
    }
    text
}

#[test]
fn a_run_is_listed_once_per_revision_even_when_its_folder_disappears() {
    let workspace = TempWorkspace::new("run-text-cache");
    let run_dir = workspace.child("run-1");
    fs::create_dir_all(run_dir.join("art")).unwrap();
    fs::write(run_dir.join("art").join("reply.md"), "429 rate limit").unwrap();
    let cache = RunTextCache::default();
    let listings = Cell::new(0);
    let read = || {
        listings.set(listings.get() + 1);
        read_stage_files(&run_dir)
    };

    let first = cache.get_or_read("run-1", 3, read);
    fs::remove_dir_all(&run_dir).unwrap();
    let second = cache.get_or_read("run-1", 3, read);

    assert_eq!(first, "429 rate limit");
    assert_eq!(second, first);
    assert_eq!(listings.get(), 1, "the second pass listed nothing");
    let third = cache.get_or_read("run-1", 4, read);
    assert_eq!(third, "");
    assert_eq!(listings.get(), 2);
}
