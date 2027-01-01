use crate::pr_attention::ATTENTION_FILE;
use crate::pr_drafts::DRAFTS_FILE;
use crate::pr_marks::MARKS_FILE;
use crate::pr_viewed::VIEWED_FILE;
use aidp_gateway_base::json_store::JsonStore;
use aidp_testkit::temp_workspace::TempWorkspace;
use std::collections::BTreeMap;

const DOCUMENT: &str = "document.json";
const CORRUPT_DOCUMENT: &str = "{ broken";
const KEY: &str = "key";

type Counts = BTreeMap<String, u32>;

#[test]
fn an_update_is_saved_and_read_back() {
    let workspace = TempWorkspace::new("json-store-update");
    let file = workspace.path().join(DOCUMENT);
    let store = JsonStore::<Counts>::new(file.clone());
    assert!(store.read().is_empty());
    store
        .update(|counts| counts.insert(KEY.to_string(), 1))
        .unwrap();
    assert_eq!(JsonStore::<Counts>::new(file).read().get(KEY), Some(&1));
}

#[test]
fn an_update_without_change_writes_nothing() {
    let workspace = TempWorkspace::new("json-store-unchanged");
    let file = workspace.path().join(DOCUMENT);
    JsonStore::<Counts>::new(file.clone())
        .update(|_| ())
        .unwrap();
    assert!(!file.exists());
}

#[test]
fn an_unreadable_document_is_never_overwritten() {
    let workspace = TempWorkspace::new("json-store-corrupt");
    let file = workspace.path().join(DOCUMENT);
    std::fs::write(&file, CORRUPT_DOCUMENT).unwrap();
    let store = JsonStore::<Counts>::new(file.clone());
    assert!(store.read().is_empty());
    assert!(store
        .update(|counts| counts.insert(KEY.to_string(), 1))
        .is_err());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), CORRUPT_DOCUMENT);
}

#[test]
fn every_pull_request_document_is_reported_when_unreadable() {
    let workspace = TempWorkspace::new("json-store-report");
    let expected = [MARKS_FILE, DRAFTS_FILE, VIEWED_FILE, ATTENTION_FILE];
    for file in expected {
        std::fs::write(workspace.path().join(file), CORRUPT_DOCUMENT).unwrap();
    }
    let reported: Vec<String> = crate::unreadable_documents::unreadable_documents(workspace.path())
        .into_iter()
        .map(|document| document.file)
        .collect();
    assert_eq!(reported, expected);
}
