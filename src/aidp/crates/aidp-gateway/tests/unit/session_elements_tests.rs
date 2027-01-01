use super::*;
use aidp_testkit::temp_workspace::TempWorkspace;
use serde_json::json;

const CWD: &str = "/repo";

fn tool(name: &str, input: Value, at: u64) -> Value {
    json!({ "kind": "tool_use", "name": name, "input": input, "ts": at })
}

fn texts(text: &str, at: u64) -> Value {
    json!({ "kind": "text", "text": text, "ts": at })
}

fn targets(list: &[SessionElement]) -> Vec<&str> {
    list.iter().map(|item| item.target.as_str()).collect()
}

#[test]
fn collects_tool_files_dedupes_and_sorts_by_recency() {
    let events = vec![
        tool("Read", json!({ "file_path": "/repo/a.rs" }), 10),
        tool("Edit", json!({ "file_path": "/repo/b.rs" }), 20),
        tool("Edit", json!({ "file_path": "/repo/a.rs" }), 30),
        tool("Write", json!({ "path": "docs/c.md" }), 5),
    ];
    let list = elements_from_events(&events, CWD, Vec::new());
    assert_eq!(
        targets(&list),
        vec!["/repo/a.rs", "/repo/b.rs", "/repo/docs/c.md"]
    );
    assert_eq!(list[0].at, Some(30));
    assert_eq!(list[0].name, "a.rs");
    assert!(list
        .iter()
        .all(|item| item.kind == SessionElementKind::File));
}

#[test]
fn directory_tools_are_not_files_and_web_tools_give_links() {
    let events = vec![
        tool("Grep", json!({ "path": "/repo/src", "pattern": "x" }), 1),
        tool("WebFetch", json!({ "url": "https://example.com/doc" }), 2),
    ];
    let list = elements_from_events(&events, CWD, Vec::new());
    assert_eq!(targets(&list), vec!["https://example.com/doc"]);
    assert_eq!(list[0].kind, SessionElementKind::Web);
    assert_eq!(list[0].name, "example.com");
}

#[test]
fn texts_raise_links_and_image_paths_and_image_events_are_images() {
    let events = vec![
        texts(
            "Voir [la doc](https://rust-lang.org/learn). Aussi https://a.io/x, merci",
            7,
        ),
        texts("Capture : MEDIA:/tmp/shot.png", 8),
        json!({ "kind": "image", "path": "/tmp/shot.png", "ts": 9 }),
        json!({ "kind": "image", "path": "/tmp/other.jpg", "ts": 3 }),
    ];
    let list = elements_from_events(&events, CWD, Vec::new());
    assert_eq!(
        targets(&list),
        vec![
            "/tmp/shot.png",
            "https://a.io/x",
            "https://rust-lang.org/learn",
            "/tmp/other.jpg"
        ]
    );
    assert_eq!(list[0].kind, SessionElementKind::Image);
    assert_eq!(list[0].at, Some(9));
    assert_eq!(list[1].kind, SessionElementKind::Web);
}

#[test]
fn attachments_are_listed_from_the_uploads_folder_and_win_the_kind() {
    let workspace = TempWorkspace::new("gw-elements");
    let uploads = workspace.path().join("s1.uploads");
    std::fs::create_dir_all(&uploads).unwrap();
    std::fs::write(uploads.join("notes.txt"), "x").unwrap();
    let attached = attachments_in(&uploads);
    assert_eq!(attached.len(), 1);
    assert_eq!(attached[0].kind, SessionElementKind::Attachment);
    assert_eq!(attached[0].name, "notes.txt");
    let touched = attached[0].target.clone();
    let events = vec![tool("Read", json!({ "file_path": touched }), 1)];
    let list = elements_from_events(&events, CWD, attached);
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].kind, SessionElementKind::Attachment);
    assert!(attachments_in(&workspace.path().join("missing")).is_empty());
}

#[test]
fn the_list_is_bounded() {
    let events: Vec<Value> = (0..MAX_ELEMENTS + 20)
        .map(|n| {
            tool(
                "Read",
                json!({ "file_path": format!("/repo/f{n}.rs") }),
                n as u64,
            )
        })
        .collect();
    assert_eq!(
        elements_from_events(&events, CWD, Vec::new()).len(),
        MAX_ELEMENTS
    );
}

#[test]
fn urls_of_ignores_bare_schemes_and_trailing_punctuation() {
    assert_eq!(urls_of("https:// ou http://x.y/z)."), vec!["http://x.y/z"]);
    assert!(urls_of("rien ici").is_empty());
}
