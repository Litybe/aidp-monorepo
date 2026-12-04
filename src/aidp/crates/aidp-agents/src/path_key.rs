//! Comparison of project paths as providers report them.

/// `path` with `/` separators and no trailing slash, lowercased on Windows.
pub fn path_key(path: &str) -> String {
    let unified = path.trim().replace('\\', "/");
    let trimmed = unified.trim_end_matches('/');
    if cfg!(windows) {
        trimmed.to_lowercase()
    } else {
        trimmed.to_string()
    }
}

/// True when `a` and `b` name the same path once normalised by [`path_key`].
pub fn same_path(a: &str, b: &str) -> bool {
    path_key(a) == path_key(b)
}
