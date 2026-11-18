//! Names, markers and limits of the legacy state archive (`aidp vault archive-legacy`).

/// Folder of the state directory that receives the archives, one subfolder per run of the command.
pub const ARCHIVE_DIR: &str = "legacy-archive";
/// Manifest written in each archive folder.
pub const MANIFEST_FILE: &str = "manifest.json";
/// Name prefix under which a resumed archive keeps the manifest it replaces.
pub const PREVIOUS_MANIFEST_PREFIX: &str = "manifest-previous-";
/// `chrono` format of an archive folder name (UTC).
pub const TIMESTAMP_FORMAT: &str = "%Y%m%dT%H%M%SZ";
/// Legacy ticket folder of the vault.
pub const TODO_DIR: &str = "TODO";
/// Legacy session records folder of the state directory.
pub const SESSIONS_DIR: &str = "sessions";
/// Folder of the state directory holding the legacy vault index.
pub const MEMORY_DIR: &str = "memory";
/// Name prefix of the legacy vault index database and its sidecar files.
pub const VAULT_INDEX_PREFIX: &str = "vault-index.sqlite";
/// Folder of the state directory holding the legacy native run index.
pub const NATIVE_RUNS_DIR: &str = "native-runs";
/// Legacy native run index file.
pub const NATIVE_RUNS_INDEX_FILE: &str = "index.json";
/// Legacy dispatcher state file of the state directory.
pub const DISPATCHER_FILE: &str = "dispatcher.json";
/// `meta` row of the dispatcher state.
pub const META_DISPATCHER_STATE: &str = "dispatcher_state";
/// `meta` row holding the ticket import report.
pub const META_TICKETS_REPORT: &str = "tickets_import_report";
/// Extension of the legacy session records.
pub const SESSION_RECORD_SUFFIX: &str = ".json";
/// Name prefix of every generated note.
pub const NOTE_PREFIX: &str = "_";
/// Extension of a note.
pub const NOTE_SUFFIX: &str = ".md";
/// Name of the generated dashboard note, directly under `Pipelines`.
pub const DASHBOARD_NOTE: &str = "_Pipelines.md";
/// Name of the generated flow note, in a ticket folder.
pub const FLOW_NOTE: &str = "_flow.md";
/// Folder name of a ticket's flow.
pub const FLOW_FOLDER: &str = "flow";
/// Fence of a note's frontmatter.
pub const FRONTMATTER_FENCE: &str = "---";
/// Frontmatter key the generator wrote first, followed by the note kind.
pub const KIND_KEY_PREFIX: &str = "aidp: ";
/// Last line of every generated note but the flow note.
pub const GENERATED_FOOTER: &str =
    "*Note générée par `aidp` — toute édition manuelle sera écrasée au prochain run.*";
/// Frontmatter line the flow note carries.
pub const FLOW_NOTE_TAGS_LINE: &str = "tags: [aidp/flow]";
/// Heading prefix of the flow note.
pub const FLOW_NOTE_HEADING_PREFIX: &str = "# Flow ";
/// Lines a frontmatter may span before the note is no longer taken for a generated one.
pub const FRONTMATTER_MAX_LINES: usize = 40;
/// Largest note read to recognise it; a bigger file was never generated.
pub const NOTE_MAX_BYTES: u64 = 1_048_576;
/// Deepest folder level (under `Pipelines`) the scan looks into.
pub const SCAN_MAX_DEPTH: usize = 10;
/// Level of a ticket folder under `Pipelines`.
pub const TICKET_DEPTH: usize = 2;
/// Level of a run folder, a ticket-level stage folder or a flow folder under `Pipelines`.
pub const RUN_DEPTH: usize = 3;
/// Issues printed per list in the text rendering.
pub const TEXT_ISSUE_LIMIT: usize = 20;
/// Reason listed for a `native-run.json` with no `run-state.json` beside it.
pub const NATIVE_WITHOUT_STATE_REASON: &str = "native-run.json without a run-state.json beside it";
/// Reason listed for run files deeper than the run importer reads.
pub const BEYOND_IMPORT_DEPTH_REASON: &str = "not a run folder: deeper than the run importer reads (repo/feature/run id), so it is not imported and stays in place";
/// Reason listed for a file of the ticket folder that no importer reads.
pub const UNREAD_FILE_REASON: &str =
    "not read by any importer (nothing of it is in the database); it is moved with its folder";
