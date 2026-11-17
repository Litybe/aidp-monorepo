/// `meta` key prefix of the failed-pass counter of an importer.
pub const ATTEMPTS_PREFIX: &str = "import_attempts:";
/// `meta` key prefix of the state of an importer that was given up.
pub const FAILED_PREFIX: &str = "import_failed:";
/// Identical failed passes in a row before an importer is given up.
pub const FAILURE_LIMIT: u32 = 3;
/// Savepoint wrapped around one imported row.
pub const SAVEPOINT: &str = "import_row";
