//! Check of the TypeScript generated for the Studio.

use std::fs;
use std::path::Path;

const UPDATE_ENV: &str = "AIDP_UPDATE_TS";
const GENERATED_DIR: &str = "../../../aidp-studio/src/api/generated";

/// Asserts that the committed `<name>.ts` equals `expected`; rewrites it first when `AIDP_UPDATE_TS` is set.
///
/// # Panics
/// When the file is stale or cannot be written.
pub fn check_generated_ts(name: &str, expected: &str) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join(GENERATED_DIR);
    let path = dir.join(format!("{name}.ts"));
    let expected = expected.replace("\r\n", "\n");
    if std::env::var_os(UPDATE_ENV).is_some() {
        fs::create_dir_all(&dir).unwrap();
        fs::write(&path, &expected).unwrap();
    }
    let committed = fs::read_to_string(&path)
        .unwrap_or_default()
        .replace("\r\n", "\n");
    assert_eq!(
        committed,
        expected,
        "{} is stale: run `{UPDATE_ENV}=1 cargo test -p aidp-api-types -p aidp-unity -p aidp-gateway ts_bindings` and commit src/aidp-studio/src/api/generated",
        path.display()
    );
}
