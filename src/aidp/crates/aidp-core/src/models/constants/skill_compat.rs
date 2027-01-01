//! Names used to read the `aidp` version a skill requires.

/// Separator between the numeric parts of a version.
pub const VERSION_SEPARATOR: char = '.';
/// Start of a pre-release or build suffix, ignored when comparing versions.
pub const VERSION_SUFFIX_MARKERS: [char; 2] = ['-', '+'];
