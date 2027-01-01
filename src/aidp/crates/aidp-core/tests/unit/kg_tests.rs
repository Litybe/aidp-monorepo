#[test]
fn graphify_bin_paths_refused() {
    for bad in ["./evil", "C:evil", "..\\x", "", ".", "..", "/usr/bin/g"] {
        let e = super::validate_bare_program(bad).unwrap_err();
        assert!(e.contains("graphify_bin"), "{e}");
    }
    assert!(super::validate_bare_program("graphify").is_ok());
}

#[test]
fn graphify_bin_env_override_honoured() {
    std::env::set_var("AIDP_GRAPHIFY_BIN", "C:/tools/graphify.exe");
    let r = super::graphify_program("./evil");
    std::env::remove_var("AIDP_GRAPHIFY_BIN");
    assert_eq!(
        r.unwrap(),
        Some(std::path::PathBuf::from("C:/tools/graphify.exe"))
    );
}

#[test]
fn absolute_cache_dir_refused_and_not_created() {
    let ws = tmp_ws("kg-abs-cache");
    let target = ws.path().join("outside-abs");
    let s = KnowledgeGraphSettings {
        enabled: true,
        cache_dir: target.to_string_lossy().into_owned(),
        ..KnowledgeGraphSettings::default()
    };
    let st = ensure(&s, ws.path(), None);
    assert_eq!(st.status, KnowledgeGraphStatus::Failed);
    assert!(st.reason.as_deref().unwrap().contains("cache_dir"));
    assert!(!target.exists());
    assert!(super::resolve_cache_dir(ws.path(), "../x").is_err());
    assert!(super::resolve_cache_dir(ws.path(), "a/../../x").is_err());
}

#[test]
fn relative_cache_dir_ok() {
    let ws = tmp_ws("kg-rel-cache");
    assert_eq!(
        super::resolve_cache_dir(ws.path(), ".aidp/graph").unwrap(),
        ws.path().join(".aidp/graph")
    );
    assert!(super::resolve_cache_dir(ws.path(), "a/../b").is_ok());
}

#[test]
fn symlinked_cache_ancestor_outside_workspace_is_refused() {
    let ws = tmp_ws("kg-symlink-cache");
    let outside = tempfile::tempdir().unwrap();
    let link = ws.path().join("cache");
    #[cfg(unix)]
    let symlinked = std::os::unix::fs::symlink(outside.path(), &link).is_ok();
    #[cfg(windows)]
    let symlinked = std::os::windows::fs::symlink_dir(outside.path(), &link).is_ok();
    #[cfg(not(any(unix, windows)))]
    let symlinked = false;
    if !symlinked {
        // Unprivileged environment (e.g. Windows without dev mode/admin) —
        // symlink creation itself failed, nothing to test.
        return;
    }
    assert!(super::resolve_cache_dir(ws.path(), "cache/graph").is_err());
}

use super::*;
use aidp_testkit::temp_workspace::TempWorkspace;

fn tmp_ws(label: &str) -> TempWorkspace {
    TempWorkspace::new(label)
}

#[test]
fn defaults_match_schema() {
    let s = KnowledgeGraphSettings::default();
    assert!(!s.enabled);
    assert_eq!(s.cache_dir, "graphify-out");
    assert_eq!(s.refresh, Refresh::Never);
    assert!(s.include.is_empty());
    assert!(s.code_only);
    assert_eq!(s.graphify_bin, "graphify");
    // v4 run artefacts live under .aidp/, not .cursor/pipelines/.
    assert!(s.exclude.iter().any(|p| p == ".aidp/**"));
    assert!(s.exclude.iter().any(|p| p == ".git/**"));
    assert!(s.exclude.iter().any(|p| p == "graphify-out/**"));
}

// WI-P2-9: a graph is usable only if it parses and has nodes.
#[test]
fn graph_usability_probe() {
    let ws = tmp_ws("usable");
    let p = ws.path().join("graph.json");
    std::fs::write(&p, r#"{"node_count":12}"#).unwrap();
    assert!(graph_is_usable(&p));
    std::fs::write(&p, r#"{"nodes":[]}"#).unwrap();
    assert!(!graph_is_usable(&p), "empty nodes array is not usable");
    std::fs::write(&p, "{}").unwrap();
    assert!(!graph_is_usable(&p), "empty object is not usable");
    std::fs::write(&p, "not json").unwrap();
    assert!(!graph_is_usable(&p), "unparseable is not usable");
    assert!(
        !graph_is_usable(&ws.path().join("missing.json")),
        "missing file is not usable"
    );
    let _ = std::fs::remove_dir_all(ws.path());
}

// WI-P3-3: under code_only, only known non-code files are spared from
// invalidating the cache; unknown/extension-less files stay conservative.
#[test]
fn code_only_freshness_classification() {
    assert!(noncode_under_code_only(Path::new("README.md"), true));
    assert!(noncode_under_code_only(Path::new("docs/x.JSON"), true)); // case-insensitive
    assert!(!noncode_under_code_only(Path::new("src/x.rs"), true)); // code → can invalidate
    assert!(!noncode_under_code_only(Path::new("weird.xyz"), true)); // unknown → conservative
    assert!(!noncode_under_code_only(Path::new("Makefile"), true)); // no ext → conservative
    assert!(!noncode_under_code_only(Path::new("README.md"), false)); // code_only off → unchanged
}

#[test]
fn refresh_round_trips() {
    for r in [Refresh::Lazy, Refresh::Always, Refresh::Never] {
        let s = serde_json::to_string(&r).unwrap();
        let back: Refresh = serde_json::from_str(&s).unwrap();
        assert_eq!(r, back);
    }
    assert_eq!(serde_json::to_string(&Refresh::Lazy).unwrap(), "\"lazy\"");
    assert_eq!(serde_json::to_string(&Refresh::Never).unwrap(), "\"never\"");
}

#[test]
fn status_serializes_lowercase() {
    assert_eq!(
        serde_json::to_string(&KnowledgeGraphStatus::Fresh).unwrap(),
        "\"fresh\""
    );
    assert_eq!(KnowledgeGraphStatus::Failed.as_str(), "failed");
}

#[test]
fn has_graph_requires_a_path() {
    let mut s = KnowledgeGraphState::failed("x");
    assert!(!s.has_graph());
    s.graph_json = Some("/abs/graph.json".into());
    assert!(s.has_graph());
}

#[test]
fn skipped_and_failed_constructors_set_status() {
    let s = KnowledgeGraphState::skipped("disabled");
    assert_eq!(s.status, KnowledgeGraphStatus::Skipped);
    assert_eq!(s.reason.as_deref(), Some("disabled"));
    assert!(s.graph_json.is_none());

    let f = KnowledgeGraphState::failed("graphify missing");
    assert_eq!(f.status, KnowledgeGraphStatus::Failed);
    assert_eq!(f.reason.as_deref(), Some("graphify missing"));
}

#[test]
fn path_is_excluded_prunes_dirs_and_keeps_siblings() {
    let ex = default_exclude();
    let globs = compile_globs(&ex);
    // Directories pruned via the `base/**` prefix rule.
    assert!(path_is_excluded("node_modules", true, &ex, &globs));
    assert!(path_is_excluded("target", true, &ex, &globs));
    assert!(path_is_excluded(".aidp", true, &ex, &globs));
    assert!(path_is_excluded(
        ".aidp/pipelines/run-state.json",
        false,
        &ex,
        &globs
    ));
    // Real source is kept.
    assert!(!path_is_excluded("src", true, &ex, &globs));
    assert!(!path_is_excluded("src/main.rs", false, &ex, &globs));
}

#[test]
fn ensure_is_non_blocking_when_graphify_missing() {
    let ws = tmp_ws("missing-bin");
    std::fs::write(ws.path().join("a.rs"), "fn main() {}").unwrap();
    let settings = KnowledgeGraphSettings {
        enabled: true,
        // Force a build attempt: the default is now `never` (no build), so
        // pin `lazy` to actually exercise the graphify-missing failure path.
        refresh: Refresh::Lazy,
        graphify_bin: "graphify-definitely-not-installed-xyz".into(),
        ..Default::default()
    };
    let state = ensure(&settings, ws.path(), None);
    assert_eq!(state.status, KnowledgeGraphStatus::Failed);
    assert!(!state.has_graph());
    assert!(state.reason.unwrap().contains("not found"));
    let _ = std::fs::remove_dir_all(ws.path());
}

#[test]
fn ensure_never_without_cache_is_skipped() {
    let ws = tmp_ws("never-no-cache");
    let settings = KnowledgeGraphSettings {
        enabled: true,
        refresh: Refresh::Never,
        ..Default::default()
    };
    let state = ensure(&settings, ws.path(), None);
    assert_eq!(state.status, KnowledgeGraphStatus::Skipped);
    assert!(!state.has_graph());
    let _ = std::fs::remove_dir_all(ws.path());
}

#[test]
fn ensure_never_with_cache_reuses_paths() {
    let ws = tmp_ws("never-with-cache");
    let cache = ws.path().join("graphify-out");
    std::fs::create_dir_all(&cache).unwrap();
    // A non-trivial graph (has nodes) → usable → paths injected (WI-P2-9).
    std::fs::write(cache.join("graph.json"), r#"{"node_count":3}"#).unwrap();
    let settings = KnowledgeGraphSettings {
        enabled: true,
        refresh: Refresh::Never,
        ..Default::default()
    };
    let state = ensure(&settings, ws.path(), None);
    assert_eq!(state.status, KnowledgeGraphStatus::Skipped);
    assert!(state.has_graph()); // committed-graph CI case: paths injected
    let _ = std::fs::remove_dir_all(ws.path());
}

#[test]
fn cache_is_fresh_true_when_nothing_newer() {
    let ws = tmp_ws("fresh-true");
    std::fs::write(ws.path().join("source.py"), "print('hi')").unwrap();
    std::thread::sleep(std::time::Duration::from_millis(50));
    let graph = ws.path().join("graph.json");
    std::fs::write(&graph, "{}").unwrap();
    assert!(cache_is_fresh(&graph, ws.path(), &[], &[], false));
    let _ = std::fs::remove_dir_all(ws.path());
}

#[test]
fn cache_is_fresh_false_when_a_file_is_newer() {
    let ws = tmp_ws("fresh-false");
    let graph = ws.path().join("graph.json");
    std::fs::write(&graph, "{}").unwrap();
    std::thread::sleep(std::time::Duration::from_millis(50));
    std::fs::write(ws.path().join("source.py"), "print('hi')").unwrap();
    assert!(!cache_is_fresh(&graph, ws.path(), &[], &[], false));
    let _ = std::fs::remove_dir_all(ws.path());
}

#[test]
fn cache_freshness_ignores_excluded_dirs() {
    let ws = tmp_ws("fresh-excluded");
    let graph = ws.path().join("graph.json");
    std::fs::write(&graph, "{}").unwrap();
    std::thread::sleep(std::time::Duration::from_millis(50));
    // A newer file inside an excluded dir must NOT invalidate the cache.
    let nm = ws.path().join("node_modules/pkg");
    std::fs::create_dir_all(&nm).unwrap();
    std::fs::write(nm.join("index.js"), "x").unwrap();
    assert!(cache_is_fresh(
        &graph,
        ws.path(),
        &[],
        &default_exclude(),
        false
    ));
    let _ = std::fs::remove_dir_all(ws.path());
}

#[test]
fn parse_graph_metrics_reads_counts_and_arrays() {
    let ws = tmp_ws("metrics");
    let p = ws.path().join("graph.json");
    std::fs::write(&p, r#"{"node_count":144,"communities_count":6}"#).unwrap();
    assert_eq!(parse_graph_metrics(&p), (Some(144), Some(6)));
    std::fs::write(
        &p,
        r#"{"nodes":[{"id":1},{"id":2}],"communities":[{"id":"c1"}]}"#,
    )
    .unwrap();
    assert_eq!(parse_graph_metrics(&p), (Some(2), Some(1)));
    std::fs::write(&p, r#"{"unrelated":42}"#).unwrap();
    assert_eq!(parse_graph_metrics(&p), (None, None));
    let _ = std::fs::remove_dir_all(ws.path());
}

#[test]
fn truncate_handles_unicode_safely() {
    let t = truncate("abcdé", 4);
    assert!(t.starts_with("abcd"));
    assert!(t.ends_with("..."));
    assert_eq!(truncate("éé", 2), "éé");
}

#[test]
fn ensure_names_an_invalid_exclude_in_the_reason() {
    let ws = tmp_ws("invalid-glob");
    let settings = KnowledgeGraphSettings {
        enabled: true,
        refresh: Refresh::Never,
        exclude: vec!["a[".to_string()],
        ..Default::default()
    };
    let state = ensure(&settings, ws.path(), None);
    assert_eq!(state.status, KnowledgeGraphStatus::Skipped);
    assert!(state
        .reason
        .unwrap_or_default()
        .contains("invalid knowledge_graph glob \"a[\""));
}
