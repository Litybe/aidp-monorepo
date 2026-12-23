use std::path::PathBuf;

const HELPERS_FILE: &str = "helpers.js";
const RETRY_HELPERS_FILE: &str = "retry_helpers.js";
const FANOUT_HELPERS_FILE: &str = "fanout_helpers.js";
const PLAN_HELPERS_FILE: &str = "plan_helpers.js";
const POOL_HELPERS_FILE: &str = "pool_helpers.js";

const JS_FILES: &[&str] = &[
    HELPERS_FILE,
    RETRY_HELPERS_FILE,
    FANOUT_HELPERS_FILE,
    PLAN_HELPERS_FILE,
    POOL_HELPERS_FILE,
];

const JS_EXTENSION: &str = "js";

fn js_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("assets")
        .join("js")
}

#[test]
fn it_js_directory_holds_exactly_the_expected_files() {
    let mut found: Vec<String> = std::fs::read_dir(js_dir())
        .expect("assets/js directory must exist")
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some(JS_EXTENSION))
        .filter_map(|path| {
            path.file_name()
                .map(|name| name.to_string_lossy().into_owned())
        })
        .collect();
    found.sort();
    let mut expected: Vec<String> = JS_FILES.iter().map(|name| name.to_string()).collect();
    expected.sort();
    assert_eq!(found, expected);
}
