use super::knowledge_proposals::HISTORY_DIR;
use super::sessions::JOURNAL_DIR;
pub use aidp_util::names::PROJECTS_FILE;

/// Folder of the BIBLE under a project.
pub const BIBLE_DIR: &str = ".claude/BIBLE";
/// Folders of the documents under a project: a game keeps `Docs`, the aidp repository also documents `skill` and `src/aidp/docs`.
pub const DOC_DIRS: [&str; 3] = ["Docs", "skill", "src/aidp/docs"];
/// Readme indexed with the documents.
pub const README_FILE: &str = "README.md";
/// Folder of the C# code under a project.
pub const CODE_DIR: &str = "Assets";
/// Graphify graph relative to a project.
pub const GRAPH_FILE: &str = "graphify-out/graph.json";
/// Folder of the memory database under the gateway directory.
pub const MEMORY_DIR: &str = "memory";
/// File name of the memory database.
pub const DB_FILE: &str = "memory.db";
/// File a pipeline stage writes its memory proposals into.
pub const PROPOSALS_FILE: &str = "memory-proposals.json";
/// Directories never entered while indexing.
pub const EXCLUDED_DIRS: &[&str] = &[
    "Library",
    "Temp",
    "Logs",
    "obj",
    "bin",
    ".git",
    "node_modules",
    "graphify-out",
    "UserSettings",
    ".state",
    NOTES_DIR,
    INBOX_DIR,
    EVAL_DIR,
    HISTORY_DIR,
    JOURNAL_DIR,
];
/// Folder of the memory notes under `<vault>/Knowledge/<repo>`.
pub const NOTES_DIR: &str = "_memories";
/// Folder of the proposed knowledge notes under `<vault>/Knowledge`; never indexed.
pub const INBOX_DIR: &str = "_inbox";
/// Folder of the retrieval evaluation cases under `<vault>/Knowledge/<repo>`; never indexed.
pub const EVAL_DIR: &str = "_eval";
/// Extension of C# files.
pub const CSHARP_EXT: &str = "cs";
/// Extension of Markdown files.
pub const MARKDOWN_EXT: &str = "md";
/// Path separator stored in the index.
pub const SEPARATOR: char = '/';
/// Windows path separator folded into `SEPARATOR`.
pub const BACKSLASH: char = '\\';
/// File holding the model service settings, under the memory folder.
pub const MODEL_SETTINGS_FILE: &str = "model.json";
