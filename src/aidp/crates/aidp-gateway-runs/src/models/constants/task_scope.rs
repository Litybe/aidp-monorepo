//! Git arguments and status markers used by the per-task write attribution.

pub const NUL_SEPARATED_FLAG: &str = "-z";
pub const NUL_SEPARATOR: char = '\u{0}';

/// Files the Unity editor rewrites on its own (package resolution, imports, compilation).
/// In a Unity project the scope guards ignore them: never reported, never restored, because an
/// open editor would rewrite them at once. An entry ending in `/` is a folder, one starting with
/// `*` is a file suffix at any depth, any other entry is an exact path.
pub const UNITY_EDITOR_OWNED: &[&str] = &[
    "Packages/packages-lock.json",
    "ProjectSettings/",
    "UserSettings/",
    "Library/",
    "Temp/",
    "Logs/",
    "obj/",
    "*.csproj",
    "*.sln",
];
