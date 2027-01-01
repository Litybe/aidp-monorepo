use super::*;
use aidp_testkit::temp_workspace::TempWorkspace;
use serde::Deserialize;
use serde_json::json;
use std::fs;

fn project_with_playtest(id: &str, files: &[&str]) -> TempWorkspace {
    let ws = TempWorkspace::new("unity-captures");
    let results = ws.child(".aidp/playtest/results");
    fs::create_dir_all(results.join(id)).unwrap();
    fs::write(
        results.join(format!("{id}.json")),
        json!({ "id": id, "passed": true }).to_string(),
    )
    .unwrap();
    for name in files {
        fs::write(results.join(id).join(name), b"x").unwrap();
    }
    ws
}

#[test]
fn only_png_and_gif_of_the_latest_playtest_are_listed() {
    let ws = project_with_playtest("issue-1-ca1", &["a.png", "run.gif", "frames.txt"]);
    let body = latest_captures(&ws.child(""));
    assert_eq!(body["id"], "issue-1-ca1");
    assert_eq!(body["passed"], true);
    let paths: Vec<&str> = body["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|file| file["path"].as_str().unwrap())
        .collect();
    assert_eq!(paths, ["issue-1-ca1/a.png", "issue-1-ca1/run.gif"]);
}

#[test]
fn no_playtest_gives_an_empty_listing() {
    let ws = TempWorkspace::new("unity-captures-none");
    let body = latest_captures(&ws.child(""));
    assert!(body["id"].is_null());
    assert_eq!(body["files"], json!([]));
}

#[test]
fn an_id_leaving_the_results_folder_lists_nothing() {
    let ws = project_with_playtest("..", &[]);
    let body = latest_captures(&ws.child(""));
    assert!(body["id"].is_null());
}

#[test]
fn a_listing_keeps_its_wire_text() {
    let ws = project_with_playtest("pt", &["a.png"]);

    let body = latest_captures(&ws.child(""));

    assert_eq!(
        body,
        json!({
            "id": "pt",
            "passed": true,
            "files": [{ "path": "pt/a.png", "size": 1, "kind": "png" }],
        })
    );
    let listing = CaptureList::deserialize(&body).unwrap();
    assert_eq!(listing.files[0].size, 1);
}
