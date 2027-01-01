use std::path::{Path, PathBuf};

/// What a module calls when it owns a JSON document it must not save over.
const STORE_MARKERS: [&str; 2] = ["JsonStore<", "load_list("];
const SOURCE_DIRS: [&str; 2] = ["src", "../aidp-gateway-sessions/src"];
const REPORT: &str = include_str!("../../src/unreadable_documents.rs");

fn modules_holding_a_store(root: &Path, dir: &Path, found: &mut Vec<String>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path: PathBuf = entry.unwrap().path();
        if path.is_dir() {
            modules_holding_a_store(root, &path, found);
            continue;
        }
        let source = std::fs::read_to_string(&path).unwrap_or_default();
        if STORE_MARKERS.iter().any(|marker| source.contains(marker)) {
            let module = path.strip_prefix(root).unwrap().with_extension("");
            let parts: Vec<_> = module.iter().map(|part| part.to_string_lossy()).collect();
            found.push(parts.join("::"));
        }
    }
}

#[test]
fn every_module_holding_a_store_reports_its_unreadable_document() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut modules = Vec::new();
    for dir in SOURCE_DIRS {
        let root = manifest.join(dir);
        modules_holding_a_store(&root, &root, &mut modules);
    }
    assert!(
        modules.contains(&"mcp_hub_store".to_string()),
        "{modules:?}"
    );
    for module in modules {
        let call = format!("crate::{module}::document_error(");
        assert!(REPORT.contains(&call), "{call} is missing");
    }
}
