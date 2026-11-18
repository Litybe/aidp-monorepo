/// Third character of a verbatim prefix: `\\?\`.
pub const DEVICE_QUESTION: char = '?';
/// Component that follows a verbatim prefix for a network share.
pub const UNC_MARKER: &str = "UNC";
/// Start of a plain network path.
pub const UNC_PREFIX: &str = "\\\\";
/// What an earlier build stored for a verbatim network path after stripping `\\?\` only.
pub const MALFORMED_UNC_PREFIX: &str = "UNC\\";
/// Meta key recording that the stored paths were rewritten to the plain spelling.
pub const META_PLAIN_PATHS_DONE: &str = "plain_paths_migrated";
/// Meta key holding the vault root a database serves.
pub const META_VAULT_ROOT: &str = "vault_root";
/// Meta key prefix of the legacy run import markers, followed by the tree path.
pub const META_RUNS_IMPORTED_PREFIX: &str = "runs_imported:";
/// Meta key prefix of the legacy run import reports, followed by the tree path.
pub const META_RUNS_REPORT_PREFIX: &str = "runs_import_report:";
/// Meta key prefix of the progress of a run import, followed by the tree path.
pub const META_RUNS_PROGRESS_PREFIX: &str = "runs_import_progress:";
/// Meta key prefix of the flow import markers, followed by the vault path.
pub const META_FLOWS_IMPORTED_PREFIX: &str = "flows_imported:";
/// Meta key prefix of the flow import reports, followed by the vault path.
pub const META_FLOWS_REPORT_PREFIX: &str = "flows_import_report:";
/// Meta key prefix of the progress of a flow import, followed by the vault path.
pub const META_FLOWS_PROGRESS_PREFIX: &str = "flows_import_progress:";
/// Importer kind of the legacy run import; followed by the tree path.
pub const IMPORT_KIND_RUNS: &str = "runs:";
/// Importer kind of the flow import; followed by the vault path.
pub const IMPORT_KIND_FLOWS: &str = "flows:";
/// `meta` key prefixes whose key ends with a path (the importer kinds sit behind the attempt
/// and failure prefixes of `import_state`).
pub const PATH_KEYED_PREFIXES: [&str; 10] = [
    META_RUNS_IMPORTED_PREFIX,
    META_RUNS_REPORT_PREFIX,
    META_RUNS_PROGRESS_PREFIX,
    META_FLOWS_IMPORTED_PREFIX,
    META_FLOWS_REPORT_PREFIX,
    META_FLOWS_PROGRESS_PREFIX,
    "import_attempts:runs:",
    "import_attempts:flows:",
    "import_failed:runs:",
    "import_failed:flows:",
];
/// Meta key recording that the stored session paths were rewritten to the plain spelling.
pub const META_SESSION_PATHS_DONE: &str = "session_paths_migrated";
