//! Constants for copy-on-write Unity Library cloning.

pub const LIBRARY_DIR: &str = "Library";
pub const LIBRARY_NEW_DIR: &str = "Library.uwt-new";
pub const LIBRARY_OLD_DIR: &str = "Library.uwt-old";
pub const GOLDEN_SUBDIR: &str = "uwt/golden";
pub const GOLDEN_NEW_SUBDIR: &str = "uwt/golden.new";
pub const GOLDEN_OLD_SUBDIR: &str = "uwt/golden.old";
pub const GOLDEN_INDEX_FILE: &str = "uwt/golden.index";
pub const GOLDEN_META_FILE: &str = "golden.txt";
pub const HYDRATION_MARKER: &str = ".uwt-hydration.txt";
pub const ENV_UWT_CACHE_ROOT: &str = "UWT_CACHE_ROOT";
pub const BUSY_SUFFIX: &str = ".uwt-busy";
pub const PROBE_BYTES: usize = 8 * 1024 * 1024;
pub const PROBE_DIR_PREFIX: &str = ".uwt-probe-";
pub const PROBE_SRC_FILE: &str = "probe.bin";
pub const PROBE_DST_DIR: &str = "dst";
pub const REFS_MAX: u64 = 8176;
pub const MIN_CLONE_CHECK_BYTES: u64 = 65_536;
pub const MAX_CLONE_CHECK_FILES: usize = 32;
pub const MIN_CLONE_REFCOUNT: u64 = 2;
pub const ROBOCOPY_PROGRAM: &str = "robocopy";
pub const FSUTIL_PROGRAM: &str = "fsutil";
pub const ROBOCOPY_MAX_OK_EXIT: i32 = 7;
pub const ROBOCOPY_BASE_FLAGS: [&str; 11] = [
    "/E",
    "/COPY:DAT",
    "/DCOPY:DAT",
    "/R:0",
    "/W:0",
    "/NP",
    "/NDL",
    "/NJH",
    "/NJS",
    "/FP",
    "/BYTES",
];
pub const ROBOCOPY_EXCLUDE_DIRS_FLAG: &str = "/XD";
pub const ROBOCOPY_EXCLUDE_FILES_FLAG: &str = "/XF";
pub const FSUTIL_QUERY_EXTENTS_ARGS: [&str; 2] = ["file", "queryextents"];
pub const LIBRARY_DENY: &[&str] = &[
    "Bee",
    "BuildPlayerData",
    "BurstCache",
    "PlayerDataCache",
    "ShaderCache",
    "StateCache",
    "il2cpp_cache",
    "EditorInstance.json",
];
pub const TREE_EXCLUDE: &[&str] = &[
    "Temp",
    "Logs",
    "Obj",
    "Builds",
    "Build",
    "UserSettings",
    "MemoryCaptures",
    "Recordings",
];
pub const STRIP_NEVER: &[&str] = &[
    "Artifacts",
    "ArtifactDB",
    "ArtifactDB-lock",
    "SourceAssetDB",
    "SourceAssetDB-lock",
    "ScriptAssemblies",
    "PackageCache",
];
pub const FOREIGN_BUILD_STATE_MARKERS: &[&str] = &[
    "Temp/UnityLockfile",
    "Library/EditorInstance.json",
    "Library/Bee",
    "Library/il2cpp_cache",
];
pub const INTERLOCK_PROBE_FILES: &[&str] = &[
    "ArtifactDB-lock",
    "SourceAssetDB-lock",
    "ArtifactDB",
    "SourceAssetDB",
];
pub const META_KEY_COMMIT: &str = "commit";
pub const META_KEY_UNITY_VERSION: &str = "unity_version";
pub const META_KEY_SOURCE: &str = "source";
pub const META_KEY_CREATED_AT: &str = "created_at";
pub const META_KEY_FILES: &str = "files";
pub const META_KEY_BYTES: &str = "bytes";
pub const ACTION_HYDRATED: &str = "hydrated";
pub const ACTION_KEPT: &str = "kept";
pub const INTERLOCK_CLOSED: &str = "closed";
pub const INTERLOCK_BUSY: &str = "busy";
pub const INTERLOCK_UNAVAILABLE: &str = "unavailable";
