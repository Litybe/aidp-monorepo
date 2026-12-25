//! Local views: root and extension guard, confinement, denied names, MIME and headers, token table.

use super::{is_viewable_name, percent_encode, serve};
use crate::models::constants::local_view::{CONTENT_SECURITY_POLICY, MAX_TOKENS, PAGE_SCRIPT};
use crate::models::local_views::LocalViews;
use crate::run_files::RunFilesReply;
use crate::session_images::{guard_path, Refusal};
use aidp_testkit::TempWorkspace;
use std::fs;

const PAGE: &str = "<html><body><p>hi</p></body></html>";
const MIME_HTML: &str = "text/html; charset=utf-8";
const MIME_SVG: &str = "image/svg+xml";
const MIME_CSS: &str = "text/css; charset=utf-8";
const REASON: &str = "refused";

fn segments(names: &[&str]) -> Vec<String> {
    names.iter().map(ToString::to_string).collect()
}

fn fixture() -> TempWorkspace {
    let ws = TempWorkspace::new("local-view");
    fs::create_dir_all(ws.child("site/css")).unwrap();
    fs::write(ws.child("site/index.html"), PAGE).unwrap();
    fs::write(ws.child("site/shape.svg"), "<svg/>").unwrap();
    fs::write(ws.child("site/css/a.css"), "p{}").unwrap();
    fs::write(ws.child("site/.env"), "SECRET=1").unwrap();
    fs::write(ws.child("secret.txt"), "outside").unwrap();
    ws
}

fn served(ws: &TempWorkspace, names: &[&str]) -> RunFilesReply {
    serve(&ws.child("site"), &segments(names))
}

#[test]
fn html_gets_the_page_script_and_sandbox_csp() {
    let ws = fixture();
    let RunFilesReply::File(file) = served(&ws, &["index.html"]) else {
        panic!("expected a file");
    };
    let text = String::from_utf8(file.bytes).unwrap();
    assert_eq!(
        text,
        format!("<html><body><p>hi</p></body></html>{PAGE_SCRIPT}")
    );
    assert_eq!(file.content_type, MIME_HTML);
    assert_eq!(file.content_security_policy, Some(CONTENT_SECURITY_POLICY));
}

#[test]
fn svg_and_css_keep_their_mime_and_stay_untouched() {
    let ws = fixture();
    let RunFilesReply::File(svg) = served(&ws, &["shape.svg"]) else {
        panic!("expected a file");
    };
    assert_eq!(
        (svg.content_type, svg.bytes),
        (MIME_SVG, b"<svg/>".to_vec())
    );
    let RunFilesReply::File(css) = served(&ws, &["css", "a.css"]) else {
        panic!("expected a file");
    };
    assert_eq!(css.content_type, MIME_CSS);
    assert_eq!(css.content_security_policy, Some(CONTENT_SECURITY_POLICY));
}

#[test]
fn denied_names_are_refused_with_403() {
    let ws = fixture();
    assert!(matches!(
        served(&ws, &[".env"]),
        RunFilesReply::Error(403, _)
    ));
}

#[test]
fn parent_escape_and_missing_files_are_404() {
    let ws = fixture();
    assert!(matches!(
        served(&ws, &["..", "secret.txt"]),
        RunFilesReply::Error(404, _)
    ));
    assert!(matches!(
        served(&ws, &["nope.html"]),
        RunFilesReply::Error(404, _)
    ));
    assert!(matches!(
        served(&ws, &["css"]),
        RunFilesReply::Error(404, _)
    ));
}

#[test]
fn root_file_must_be_viewable_and_under_a_root() {
    let ws = fixture();
    let root = vec![ws.child("site")];
    let page = ws.child("site/index.html");
    assert!(guard_path(&page.to_string_lossy(), &root, is_viewable_name, REASON).is_ok());
    let checkout = ws.child("site/.aidp/worktrees/s1");
    fs::create_dir_all(&checkout).unwrap();
    let session_page = checkout.join("page.html");
    fs::write(&session_page, PAGE).unwrap();
    assert!(guard_path(
        &session_page.to_string_lossy(),
        &root,
        is_viewable_name,
        REASON
    )
    .is_ok());
    for refused in ["site/css/a.css", "site/.env", "secret.txt"] {
        let path = ws.child(refused);
        assert!(matches!(
            guard_path(&path.to_string_lossy(), &root, is_viewable_name, REASON),
            Err(Refusal::Forbidden(_))
        ));
    }
    let outside = ws.child("secret.html");
    fs::write(&outside, PAGE).unwrap();
    assert!(matches!(
        guard_path(&outside.to_string_lossy(), &root, is_viewable_name, REASON),
        Err(Refusal::Forbidden(_))
    ));
}

#[test]
fn tokens_are_random_unknown_ones_miss_and_one_directory_keeps_one_token() {
    let views = LocalViews::default();
    assert_eq!(views.directory("unknown"), None);
    let first = views.register("a".into());
    assert_eq!(views.register("a".into()), first);
    assert_ne!(views.register("b".into()), first);
    assert_eq!(views.directory(&first), Some("a".into()));
}

#[test]
fn a_full_table_evicts_the_least_recently_used_entry() {
    let views = LocalViews::default();
    let oldest = views.register("0".into());
    let tokens: Vec<String> = (1..MAX_TOKENS)
        .map(|n| views.register(n.to_string().into()))
        .collect();
    assert_eq!(views.directory(&oldest), Some("0".into()));
    let evicted = tokens.first().unwrap();
    let fresh = views.register("new".into());
    assert_eq!(views.directory(&fresh), Some("new".into()));
    assert_eq!(views.directory(evicted), None);
    assert_eq!(views.directory(&oldest), Some("0".into()));
}

#[test]
fn file_names_are_percent_encoded() {
    assert_eq!(percent_encode("a b é.html"), "a%20b%20%C3%A9.html");
}
