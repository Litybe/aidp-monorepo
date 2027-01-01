//! Art gallery: art runs only, newest first, cover choice, score, filters, cursor.

use super::{gallery, is_art, ticket_of, ArtQuery};
use aidp_gateway_base::models::native_run_view::NativeRunView;
use aidp_testkit::temp_workspace::TempWorkspace;
use aidp_testkit::write_file::write_file;
use serde_json::json;

fn view(
    ws: &TempWorkspace,
    id: &str,
    template: &str,
    status: &str,
    started: &str,
    ticket: &str,
) -> NativeRunView {
    let dir = ws.child(id);
    serde_json::from_value(json!({
        "runId": id,
        "templateId": template,
        "status": status,
        "workspace": ws.child("w"),
        "runDir": dir,
        "request": { "projectId": "p", "templateId": template, "ticket": ticket },
        "startedAt": started,
        "stages": [],
    }))
    .unwrap()
}

fn query() -> ArtQuery {
    ArtQuery {
        limit: 10,
        ..ArtQuery::default()
    }
}

fn fixture() -> (TempWorkspace, Vec<NativeRunView>) {
    let ws = TempWorkspace::new("art-assets");
    write_file(ws.path(), "r1/generate/a.png", b"png");
    write_file(ws.path(), "r1/fix/b.png", b"png");
    write_file(ws.path(), "r1/export/final.png", b"png");
    write_file(ws.path(), "r1/verify/preview_1x.png", b"png");
    write_file(
        ws.path(),
        "r1/verify/findings.json",
        br#"{"verdict":{"score_out_of_10":7.5}}"#,
    );
    write_file(ws.path(), "r2/generate/c.png", b"png");
    write_file(ws.path(), "r3/generate/d.png", b"png");
    write_file(ws.path(), "r4/report/notes.md", b"x");
    let runs = vec![
        view(
            &ws,
            "r1",
            "art-produce",
            "done",
            "2026-11-01T10:00:00Z",
            "GH-1",
        ),
        view(
            &ws,
            "r2",
            "art-fix",
            "failed",
            "2026-11-02T10:00:00Z",
            "GH-2",
        ),
        view(
            &ws,
            "r3",
            "dev-unity",
            "done",
            "2026-11-03T10:00:00Z",
            "GH-3",
        ),
        view(
            &ws,
            "r4",
            "art-review",
            "done",
            "2026-11-04T10:00:00Z",
            "GH-4",
        ),
    ];
    (ws, runs)
}

#[test]
fn lists_art_runs_with_images_newest_first() {
    let (_ws, runs) = fixture();
    let (found, next) = gallery(&runs, &query());
    let ids: Vec<&str> = found.iter().map(|r| r.run_id.as_str()).collect();
    assert_eq!(
        ids,
        vec!["r2", "r1"],
        "non-art and imageless runs are dropped"
    );
    assert!(next.is_none());
    assert_eq!(found[0].status, "failed");
}

#[test]
fn cover_prefers_export_over_preview_and_score_is_read() {
    let (_ws, runs) = fixture();
    let (found, _) = gallery(&runs, &query());
    let r1 = found.iter().find(|r| r.run_id == "r1").unwrap();
    assert_eq!(r1.cover.path, "export/final.png");
    assert_eq!(r1.images.len(), 4);
    assert_eq!(r1.score, Some(7.5));
    assert_eq!(r1.ticket.as_deref(), Some("GH-1"));
}

#[test]
fn filters_by_status_issue_and_text() {
    let (_ws, runs) = fixture();
    let by = |q: ArtQuery| gallery(&runs, &q).0.len();
    assert_eq!(
        by(ArtQuery {
            status: Some("done".into()),
            ..query()
        }),
        1
    );
    assert_eq!(
        by(ArtQuery {
            issue: Some("2".into()),
            ..query()
        }),
        1
    );
    assert_eq!(
        by(ArtQuery {
            issue: Some("GH-1".into()),
            ..query()
        }),
        1
    );
    assert_eq!(
        by(ArtQuery {
            q: Some("FINAL".into()),
            ..query()
        }),
        1
    );
    assert_eq!(
        by(ArtQuery {
            q: Some("nothing".into()),
            ..query()
        }),
        0
    );
}

#[test]
fn paginates_with_a_cursor() {
    let (_ws, runs) = fixture();
    let (first, next) = gallery(
        &runs,
        &ArtQuery {
            limit: 1,
            ..query()
        },
    );
    assert_eq!(first[0].run_id, "r2");
    let cursor = next.expect("more pages");
    let (second, next) = gallery(
        &runs,
        &ArtQuery {
            limit: 1,
            before: Some(cursor),
            ..query()
        },
    );
    assert_eq!(second[0].run_id, "r1");
    assert!(next.is_none());
}

#[test]
fn the_scan_cache_keeps_only_the_most_recent_runs() {
    use super::{remember, Scan};
    use std::collections::HashMap;
    use std::sync::Arc;
    const CAP: usize = 5;
    let mut cache: HashMap<String, Arc<Scan>> = HashMap::new();
    for index in 0..40 {
        let scan = Scan {
            stamp: "done".to_string(),
            images: Vec::new(),
            score: None,
            sequence: 0,
        };
        remember(&mut cache, &format!("run-{index}"), scan, CAP);
        assert!(cache.len() <= CAP);
    }
    let mut kept: Vec<&String> = cache.keys().collect();
    kept.sort();
    assert_eq!(cache.len(), CAP);
    assert!(cache.contains_key("run-39") && cache.contains_key("run-35"));
    assert!(!cache.contains_key("run-34") && !cache.contains_key("run-0"));
}

#[test]
fn a_run_of_another_issue_is_never_scanned() {
    let ws = TempWorkspace::new("art-other-issue");
    write_file(ws.path(), "unscanned-run/generate/a.png", b"png");
    let runs = vec![view(
        &ws,
        "unscanned-run",
        "art-produce",
        "done",
        "2026-11-01T10:00:00Z",
        "GH-1",
    )];
    let (found, _) = gallery(
        &runs,
        &ArtQuery {
            issue: Some("2".into()),
            ..query()
        },
    );
    assert_eq!(found.len(), 0);
    assert!(!aidp_util::sync::lock(super::cache()).contains_key("unscanned-run"));
}

#[test]
fn the_scan_of_a_finished_run_is_shared_not_copied() {
    let ws = TempWorkspace::new("art-shared-scan");
    write_file(ws.path(), "shared-scan-run/generate/a.png", b"png");
    let run = view(
        &ws,
        "shared-scan-run",
        "art-produce",
        "done",
        "2026-11-01T10:00:00Z",
        "GH-1",
    );
    assert!(std::sync::Arc::ptr_eq(
        &super::scan(&run),
        &super::scan(&run)
    ));
}

#[test]
fn a_purged_art_run_keeps_its_ticket_and_route() {
    let ws = TempWorkspace::new("art-purged");
    let mut full = serde_json::to_value(view(
        &ws,
        "r9",
        "dev",
        "done",
        "2026-01-01T00:00:00Z",
        "AB-9",
    ))
    .unwrap();
    full["request"]["inputs"] = json!({"route": "art", "prompt": "long"});
    let purged: NativeRunView = serde_json::from_str(
        &aidp_core::run::testing::purged_view_json(&full.to_string()).unwrap(),
    )
    .unwrap();
    assert!(purged.detail_purged);
    assert!(is_art(&purged));
    assert_eq!(ticket_of(&purged).as_deref(), Some("AB-9"));
}

#[test]
fn a_page_boundary_between_two_runs_of_the_same_instant_keeps_both() {
    let ws = TempWorkspace::new("art-cursor-tie");
    write_file(ws.path(), "a/generate/a.png", b"png");
    write_file(ws.path(), "b/generate/b.png", b"png");
    let at = "2026-11-01T10:00:00Z";
    let runs = vec![
        view(&ws, "a", "art-fix", "done", at, "GH-1"),
        view(&ws, "b", "art-fix", "done", at, "GH-2"),
    ];
    let page = |before| {
        gallery(
            &runs,
            &ArtQuery {
                limit: 1,
                before,
                ..query()
            },
        )
    };

    let (first, next) = page(None);
    assert_eq!(first[0].run_id, "b");
    let (second, _) = page(next);
    assert_eq!(second.len(), 1);
    assert_eq!(second[0].run_id, "a");
}
