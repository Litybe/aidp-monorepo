//! Copy-on-write cloning for Unity `Library/` caches via `robocopy` and `fsutil`.

use crate::error::UnityError;
use crate::models::constants::cow::{
    BUSY_SUFFIX, ENV_UWT_CACHE_ROOT, FOREIGN_BUILD_STATE_MARKERS, FSUTIL_PROGRAM,
    FSUTIL_QUERY_EXTENTS_ARGS, GOLDEN_INDEX_FILE, GOLDEN_META_FILE, GOLDEN_NEW_SUBDIR,
    GOLDEN_OLD_SUBDIR, GOLDEN_SUBDIR, HYDRATION_MARKER, INTERLOCK_PROBE_FILES, LIBRARY_DENY,
    LIBRARY_DIR, LIBRARY_NEW_DIR, LIBRARY_OLD_DIR, MAX_CLONE_CHECK_FILES, META_KEY_BYTES,
    META_KEY_COMMIT, META_KEY_CREATED_AT, META_KEY_FILES, META_KEY_SOURCE, META_KEY_UNITY_VERSION,
    MIN_CLONE_CHECK_BYTES, MIN_CLONE_REFCOUNT, PROBE_BYTES, PROBE_DIR_PREFIX, PROBE_DST_DIR,
    PROBE_SRC_FILE, REFS_MAX, ROBOCOPY_BASE_FLAGS, ROBOCOPY_EXCLUDE_DIRS_FLAG,
    ROBOCOPY_EXCLUDE_FILES_FLAG, ROBOCOPY_MAX_OK_EXIT, ROBOCOPY_PROGRAM, TREE_EXCLUDE,
};
use crate::models::constants::ready::{GIT_CHANGE_DIR, GIT_PROGRAM};
use crate::models::enums::{CowHydrateAction, CowInterlockStatus};
use crate::models::{
    CowDoctorReport, CowGoldenMeta, CowHydrateReport, CowProbeReport, CowSeedReport,
};
use aidp_core::process_runner::{ProcessRunner, ProcessSpec};
use std::fs;
use std::path::{Path, PathBuf};

pub use crate::project::is_unity_project;

fn base_cache_root(git_common_dir: &Path, cache_root_override: Option<&Path>) -> PathBuf {
    if let Some(root) = cache_root_override {
        return root.to_path_buf();
    }
    if let Some(env_root) = std::env::var_os(ENV_UWT_CACHE_ROOT) {
        if !env_root.is_empty() {
            return PathBuf::from(env_root);
        }
    }
    git_common_dir.to_path_buf()
}

/// Resolves the golden cache directory from an explicit override, env var, or git common dir.
pub fn golden_root(git_common_dir: &Path, cache_root_override: Option<&Path>) -> PathBuf {
    base_cache_root(git_common_dir, cache_root_override).join(GOLDEN_SUBDIR)
}

/// Resolves the golden index file path next to the golden cache directory.
pub fn golden_index_path(git_common_dir: &Path, cache_root_override: Option<&Path>) -> PathBuf {
    base_cache_root(git_common_dir, cache_root_override).join(GOLDEN_INDEX_FILE)
}

/// Resolves `git rev-parse --git-common-dir` for `project`, making relative output absolute.
pub fn resolve_git_common_dir(
    runner: &dyn ProcessRunner,
    project: &Path,
) -> Result<PathBuf, UnityError> {
    let spec = ProcessSpec::new(GIT_PROGRAM).args([
        GIT_CHANGE_DIR,
        &project.to_string_lossy(),
        "rev-parse",
        "--git-common-dir",
    ]);
    let output = runner.output(&spec).map_err(|source| UnityError::Spawn {
        program: GIT_PROGRAM.to_string(),
        source,
    })?;
    if !output.status.success() {
        return Err(UnityError::Git {
            command: "rev-parse --git-common-dir".to_string(),
            stderr: String::from_utf8_lossy(&output.stderr).trim().to_string(),
        });
    }
    let raw = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let path = PathBuf::from(raw);
    if path.is_absolute() {
        Ok(path)
    } else {
        Ok(project.join(path))
    }
}

/// Parses `key=value` metadata from `golden.txt`.
pub fn parse_golden_meta(text: &str) -> CowGoldenMeta {
    let mut meta = CowGoldenMeta::default();
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Some((key, value)) = trimmed.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let value = value.trim();
        match key {
            META_KEY_COMMIT if !value.is_empty() => meta.commit = Some(value.to_string()),
            META_KEY_UNITY_VERSION if !value.is_empty() => {
                meta.unity_version = Some(value.to_string())
            }
            META_KEY_SOURCE if !value.is_empty() => meta.source = Some(value.to_string()),
            META_KEY_CREATED_AT if !value.is_empty() => meta.created_at = Some(value.to_string()),
            META_KEY_FILES => {
                if let Ok(files) = value.parse::<u64>() {
                    meta.files = files;
                }
            }
            META_KEY_BYTES => {
                if let Ok(bytes) = value.parse::<u64>() {
                    meta.bytes = bytes;
                }
            }
            _ => {}
        }
    }
    meta
}

/// Formats metadata as deterministic `key=value` lines for `golden.txt`.
pub fn format_golden_meta(meta: &CowGoldenMeta) -> String {
    let mut lines = Vec::new();
    if let Some(commit) = &meta.commit {
        lines.push(format!("{META_KEY_COMMIT}={commit}"));
    }
    if let Some(version) = &meta.unity_version {
        lines.push(format!("{META_KEY_UNITY_VERSION}={version}"));
    }
    if let Some(source) = &meta.source {
        lines.push(format!("{META_KEY_SOURCE}={source}"));
    }
    if let Some(created_at) = &meta.created_at {
        lines.push(format!("{META_KEY_CREATED_AT}={created_at}"));
    }
    lines.push(format!("{META_KEY_FILES}={}", meta.files));
    lines.push(format!("{META_KEY_BYTES}={}", meta.bytes));
    let mut out = lines.join("\n");
    out.push('\n');
    out
}

/// True when robocopy exited with a non-error status (`0..=7`).
pub const fn is_robocopy_success(exit_code: i32) -> bool {
    exit_code >= 0 && exit_code <= ROBOCOPY_MAX_OK_EXIT
}

fn clone_sample(files: &[(u64, PathBuf)], min_bytes: u64, limit: usize) -> Vec<PathBuf> {
    files
        .iter()
        .filter(|(bytes, _)| *bytes >= min_bytes)
        .take(limit)
        .map(|(_, path)| path.clone())
        .collect()
}

/// Every file robocopy `/BYTES /FP` reports as copied, with its size.
fn parse_robocopy_files(stdout: &str) -> Vec<(u64, PathBuf)> {
    let mut files = Vec::new();
    for raw_line in stdout.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.ends_with('/') || line.ends_with('\\') {
            continue;
        }
        let parsed = parse_robocopy_tab_line(line).or_else(|| parse_robocopy_space_line(line));
        if let Some((bytes, path)) = parsed {
            if !path.is_empty() {
                files.push((bytes, PathBuf::from(path)));
            }
        }
    }
    files
}

fn parse_robocopy_tab_line(line: &str) -> Option<(u64, &str)> {
    if !line.contains('\t') {
        return None;
    }
    let parts: Vec<&str> = line
        .split('\t')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect();
    if parts.len() < 2 {
        return None;
    }
    let bytes = parts[parts.len() - 2].parse::<u64>().ok()?;
    Some((bytes, parts[parts.len() - 1]))
}

fn parse_robocopy_space_line(line: &str) -> Option<(u64, &str)> {
    let mut cursor = 0usize;
    let bytes_ref = line.as_bytes();
    while cursor < bytes_ref.len() {
        while cursor < bytes_ref.len() && bytes_ref[cursor].is_ascii_whitespace() {
            cursor += 1;
        }
        let start = cursor;
        while cursor < bytes_ref.len() && !bytes_ref[cursor].is_ascii_whitespace() {
            cursor += 1;
        }
        let token = &line[start..cursor];
        if let Ok(size) = token.parse::<u64>() {
            let rest = line[cursor..].trim();
            if !rest.is_empty() {
                return Some((size, rest));
            }
        }
    }
    None
}

/// Extracts the maximum block reference count from `fsutil` output (`Ref` or `refs_shared`).
pub fn parse_fsutil_refcount(stdout: &str) -> Option<u64> {
    let mut max_ref: Option<u64> = None;
    for line in stdout.lines() {
        let lower = line.to_ascii_lowercase();
        if let Some(value) = extract_labeled_number(&lower, "refs_shared")
            .or_else(|| extract_labeled_number(&lower, "refcount"))
            .or_else(|| extract_labeled_number(&lower, "ref count"))
            .or_else(|| extract_labeled_number(&lower, "ref"))
        {
            max_ref = Some(max_ref.map_or(value, |current| current.max(value)));
        }
    }
    max_ref
}

fn extract_labeled_number(lower_line: &str, label: &str) -> Option<u64> {
    let mut search_from = 0usize;
    while let Some(offset) = lower_line[search_from..].find(label) {
        let start = search_from + offset;
        let end = start + label.len();
        let boundary_ok = start == 0
            || !lower_line.as_bytes()[start - 1].is_ascii_alphanumeric()
                && lower_line.as_bytes()[start - 1] != b'_';
        let after_ok = end == lower_line.len()
            || !lower_line.as_bytes()[end].is_ascii_alphanumeric()
                && lower_line.as_bytes()[end] != b'_';
        if boundary_ok && after_ok {
            let tail = lower_line[end..]
                .trim_start_matches(|ch: char| ch.is_whitespace() || ch == ':' || ch == '=');
            if let Some(value) = parse_number_token(tail) {
                return Some(value);
            }
        }
        search_from = end;
    }
    None
}

fn parse_number_token(raw: &str) -> Option<u64> {
    let token = raw
        .split(|ch: char| ch.is_whitespace() || ch == ',' || ch == ';')
        .find(|part| !part.is_empty())?;
    if let Some(hex) = token.strip_prefix("0x") {
        u64::from_str_radix(hex, 16).ok()
    } else {
        token.parse::<u64>().ok()
    }
}

/// Remaining block references before hitting the ReFS limit.
pub const fn refs_headroom(max_refcount: u64) -> u64 {
    REFS_MAX.saturating_sub(max_refcount)
}

/// Lists build or editor lock markers present in `project`.
pub fn detect_foreign_build_state(project: &Path) -> Vec<String> {
    FOREIGN_BUILD_STATE_MARKERS
        .iter()
        .filter(|marker| project.join(marker).exists())
        .map(|marker| (*marker).to_string())
        .collect()
}

/// Probes whether Unity holds a lock on `Library/` by renaming a file to `.uwt-busy` and back.
pub fn check_editor_interlock(project: &Path) -> CowInterlockStatus {
    let library = project.join(LIBRARY_DIR);
    let Some(target) = find_interlock_probe_file(&library) else {
        return CowInterlockStatus::Unavailable;
    };
    let Some(file_name) = target.file_name() else {
        return CowInterlockStatus::Unavailable;
    };
    let busy = target.with_file_name(format!("{}{BUSY_SUFFIX}", file_name.to_string_lossy()));
    if fs::rename(&target, &busy).is_err() {
        return CowInterlockStatus::Busy;
    }
    if fs::rename(&busy, &target).is_err() {
        let _ = fs::rename(&busy, &target);
        return CowInterlockStatus::Busy;
    }
    CowInterlockStatus::Closed
}

fn find_interlock_probe_file(library: &Path) -> Option<PathBuf> {
    if !library.is_dir() {
        return None;
    }
    for candidate in INTERLOCK_PROBE_FILES {
        let path = library.join(candidate);
        if path.is_file() {
            return Some(path);
        }
    }
    let entries = fs::read_dir(library).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() {
            return Some(path);
        }
    }
    None
}

fn robocopy_spec(
    src: &Path,
    dst: &Path,
    exclude_dirs: &[&str],
    exclude_files: &[&str],
) -> ProcessSpec {
    let mut spec = ProcessSpec::new(ROBOCOPY_PROGRAM)
        .arg(src.to_string_lossy().to_string())
        .arg(dst.to_string_lossy().to_string())
        .args(ROBOCOPY_BASE_FLAGS);
    spec.timeout = None;
    if !exclude_dirs.is_empty() {
        spec = spec
            .arg(ROBOCOPY_EXCLUDE_DIRS_FLAG)
            .args(exclude_dirs.iter().copied());
    }
    if !exclude_files.is_empty() {
        spec = spec
            .arg(ROBOCOPY_EXCLUDE_FILES_FLAG)
            .args(exclude_files.iter().copied());
    }
    spec
}

fn fsutil_spec(path: &Path) -> ProcessSpec {
    ProcessSpec::new(FSUTIL_PROGRAM)
        .args(FSUTIL_QUERY_EXTENTS_ARGS)
        .arg(path.to_string_lossy().to_string())
}

fn query_refcount(runner: &dyn ProcessRunner, path: &Path) -> Result<u64, UnityError> {
    let output = runner
        .output(&fsutil_spec(path))
        .map_err(|source| UnityError::Spawn {
            program: FSUTIL_PROGRAM.to_string(),
            source,
        })?;
    if !output.status.success() {
        return Err(UnityError::CowCloneCopied {
            program: FSUTIL_PROGRAM.to_string(),
            detail: format!(
                "exit {:?}: {}",
                output.status.code(),
                String::from_utf8_lossy(&output.stderr).trim()
            ),
        });
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    parse_fsutil_refcount(&stdout).ok_or_else(|| UnityError::CowCloneCopied {
        program: FSUTIL_PROGRAM.to_string(),
        detail: format!("missing refcount for {}", path.display()),
    })
}

fn verify_clone_refcounts(
    runner: &dyn ProcessRunner,
    files: &[PathBuf],
) -> Result<(usize, u64), UnityError> {
    let mut max_ref = 0u64;
    for file in files {
        let refcount = query_refcount(runner, file)?;
        if refcount < MIN_CLONE_REFCOUNT {
            return Err(UnityError::CowCloneCopied {
                program: FSUTIL_PROGRAM.to_string(),
                detail: format!(
                    "{} has refcount {refcount} (< {MIN_CLONE_REFCOUNT})",
                    file.display()
                ),
            });
        }
        max_ref = max_ref.max(refcount);
    }
    Ok((files.len(), max_ref))
}

struct VerifiedClone {
    files: Vec<(u64, PathBuf)>,
    sampled: usize,
    max_refcount: u64,
}

fn verify_clone(runner: &dyn ProcessRunner, stdout: &str) -> Result<VerifiedClone, UnityError> {
    let files = parse_robocopy_files(stdout);
    let sample = clone_sample(&files, MIN_CLONE_CHECK_BYTES, MAX_CLONE_CHECK_FILES);
    if sample.is_empty() && !stdout.trim().is_empty() {
        return Err(UnityError::CowUnverified {
            detail: format!(
                "no file of at least {MIN_CLONE_CHECK_BYTES} bytes among the {} copied",
                files.len()
            ),
        });
    }
    let (sampled, max_refcount) = verify_clone_refcounts(runner, &sample)?;
    Ok(VerifiedClone {
        files,
        sampled,
        max_refcount,
    })
}

fn head_commit(runner: &dyn ProcessRunner, project: &Path) -> Option<String> {
    let spec = ProcessSpec::new(GIT_PROGRAM).args([
        GIT_CHANGE_DIR,
        &project.to_string_lossy(),
        "rev-parse",
        "HEAD",
    ]);
    let output = runner.output(&spec).ok()?;
    let commit = String::from_utf8_lossy(&output.stdout).trim().to_string();
    (output.status.success() && !commit.is_empty()).then_some(commit)
}

/// Probes whether `dir` supports ReFS block cloning via `robocopy` and `fsutil`, then cleans up.
pub fn cow_probe(runner: &dyn ProcessRunner, dir: &Path) -> CowProbeReport {
    let probe_dir = dir.join(format!("{PROBE_DIR_PREFIX}{}", std::process::id()));
    let src_dir = probe_dir.join("src");
    let dst_dir = probe_dir.join(PROBE_DST_DIR);
    let src_file = src_dir.join(PROBE_SRC_FILE);
    let dst_file = dst_dir.join(PROBE_SRC_FILE);
    let report = run_probe_inner(runner, dir, &src_dir, &dst_dir, &src_file, &dst_file);
    let _ = fs::remove_dir_all(&probe_dir);
    report
}

fn run_probe_inner(
    runner: &dyn ProcessRunner,
    base_dir: &Path,
    src_dir: &Path,
    dst_dir: &Path,
    src_file: &Path,
    dst_file: &Path,
) -> CowProbeReport {
    if let Err(err) = fs::create_dir_all(src_dir).and_then(|()| fs::create_dir_all(dst_dir)) {
        return CowProbeReport {
            ok: false,
            dir: base_dir.to_path_buf(),
            robocopy_exit: None,
            refcount: None,
            detail: Some(err.to_string()),
        };
    }
    if let Err(err) = fs::write(src_file, vec![0u8; PROBE_BYTES]) {
        return CowProbeReport {
            ok: false,
            dir: base_dir.to_path_buf(),
            robocopy_exit: None,
            refcount: None,
            detail: Some(err.to_string()),
        };
    }
    let output = match runner.output(&robocopy_spec(src_dir, dst_dir, &[], &[])) {
        Ok(out) => out,
        Err(err) => {
            return CowProbeReport {
                ok: false,
                dir: base_dir.to_path_buf(),
                robocopy_exit: None,
                refcount: None,
                detail: Some(err.to_string()),
            };
        }
    };
    let exit = output.status.code().unwrap_or(-1);
    if !is_robocopy_success(exit) {
        return CowProbeReport {
            ok: false,
            dir: base_dir.to_path_buf(),
            robocopy_exit: Some(exit),
            refcount: None,
            detail: Some(format!("robocopy exited with {exit}")),
        };
    }
    match query_refcount(runner, dst_file) {
        Ok(refcount) if refcount >= MIN_CLONE_REFCOUNT => CowProbeReport {
            ok: true,
            dir: base_dir.to_path_buf(),
            robocopy_exit: Some(exit),
            refcount: Some(refcount),
            detail: None,
        },
        Ok(refcount) => CowProbeReport {
            ok: false,
            dir: base_dir.to_path_buf(),
            robocopy_exit: Some(exit),
            refcount: Some(refcount),
            detail: Some(format!("refcount {refcount} < {MIN_CLONE_REFCOUNT}")),
        },
        Err(err) => CowProbeReport {
            ok: false,
            dir: base_dir.to_path_buf(),
            robocopy_exit: Some(exit),
            refcount: None,
            detail: Some(err.to_string()),
        },
    }
}

/// Reports copy-on-write readiness for `project` and its golden cache.
pub fn doctor(
    runner: &dyn ProcessRunner,
    project: &Path,
    git_common_dir: &Path,
    cache_root: Option<&Path>,
) -> CowDoctorReport {
    let unity = is_unity_project(project);
    let golden = golden_root(git_common_dir, cache_root);
    let meta_path = golden.join(GOLDEN_META_FILE);
    let golden_meta = fs::read_to_string(&meta_path)
        .ok()
        .map(|text| parse_golden_meta(&text));
    let golden_exists = golden_meta.is_some();
    let interlock = check_editor_interlock(project);
    let foreign_build_state = detect_foreign_build_state(project);
    let probe = cow_probe(runner, project);
    let max_refcount = probe.refcount;
    let headroom = refs_headroom(max_refcount.unwrap_or(0));
    let ok = unity && probe.ok && interlock != CowInterlockStatus::Busy;
    CowDoctorReport {
        ok,
        project: project.to_path_buf(),
        is_unity_project: unity,
        golden_root: golden,
        golden_exists,
        golden_meta,
        interlock,
        foreign_build_state,
        probe,
        max_refcount,
        refs_headroom: headroom,
    }
}

fn swap_dir(target: &Path, staged: &Path, backup: &Path) -> Result<(), UnityError> {
    if backup.exists() {
        fs::remove_dir_all(backup)?;
    }
    let had_target = target.exists();
    if had_target {
        fs::rename(target, backup)?;
    }
    if let Err(err) = fs::rename(staged, target) {
        if had_target {
            let _ = fs::rename(backup, target);
        }
        return Err(UnityError::Io(err));
    }
    if backup.exists() {
        let _ = fs::remove_dir_all(backup);
    }
    Ok(())
}

fn write_index_file(index_path: &Path, copied_files: &[(u64, PathBuf)]) -> Result<(), UnityError> {
    if let Some(parent) = index_path.parent() {
        fs::create_dir_all(parent)?;
    }
    let content = copied_files
        .iter()
        .map(|(_, path)| path.to_string_lossy().to_string())
        .collect::<Vec<_>>()
        .join("\n");
    fs::write(index_path, content)?;
    Ok(())
}

fn read_unity_version(project: &Path) -> Option<String> {
    let text =
        fs::read_to_string(project.join(crate::models::constants::project::UNITY_PROJECT_MARKER))
            .ok()?;
    for line in text.lines() {
        if let Some(version) = line.strip_prefix("m_EditorVersion:") {
            let trimmed = version.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

fn run_robocopy_clone(
    runner: &dyn ProcessRunner,
    src: &Path,
    dst: &Path,
    exclude_dirs: &[&str],
    exclude_files: &[&str],
) -> Result<String, UnityError> {
    let spec = robocopy_spec(src, dst, exclude_dirs, exclude_files);
    let output = runner.output(&spec).map_err(|source| UnityError::Spawn {
        program: ROBOCOPY_PROGRAM.to_string(),
        source,
    })?;
    let exit = output.status.code().unwrap_or(-1);
    if !is_robocopy_success(exit) {
        return Err(UnityError::CowCommandFailed {
            program: ROBOCOPY_PROGRAM.to_string(),
            code: exit,
            stderr: String::from_utf8_lossy(&output.stderr).trim().to_string(),
        });
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Seeds the shared golden `Library/` cache using block cloning and atomic directory swap.
pub fn seed(
    runner: &dyn ProcessRunner,
    project: &Path,
    git_common_dir: &Path,
    cache_root: Option<&Path>,
    force: bool,
) -> Result<CowSeedReport, UnityError> {
    if !is_unity_project(project) {
        return Err(UnityError::CowRefused {
            reason: format!("not a unity project: {}", project.display()),
        });
    }
    let library = project.join(LIBRARY_DIR);
    if !library.is_dir() {
        return Err(UnityError::CowRefused {
            reason: format!("missing Library directory: {}", library.display()),
        });
    }
    if check_editor_interlock(project) == CowInterlockStatus::Busy {
        return Err(UnityError::CowRefused {
            reason: "unity editor lock is active".to_string(),
        });
    }
    let base = base_cache_root(git_common_dir, cache_root);
    let golden = base.join(GOLDEN_SUBDIR);
    let golden_new = base.join(GOLDEN_NEW_SUBDIR);
    let golden_old = base.join(GOLDEN_OLD_SUBDIR);
    let golden_meta_path = golden.join(GOLDEN_META_FILE);
    if golden_meta_path.is_file() && !force {
        return Err(UnityError::CowRefused {
            reason: format!("golden cache already exists: {}", golden.display()),
        });
    }
    if golden_new.exists() {
        fs::remove_dir_all(&golden_new)?;
    }
    fs::create_dir_all(&golden_new)?;
    let mut exclude_dirs: Vec<&str> = Vec::with_capacity(LIBRARY_DENY.len() + TREE_EXCLUDE.len());
    exclude_dirs.extend_from_slice(LIBRARY_DENY);
    exclude_dirs.extend_from_slice(TREE_EXCLUDE);
    let stdout = run_robocopy_clone(runner, &library, &golden_new, &exclude_dirs, &[])?;
    let clone = verify_clone(runner, &stdout)?;
    swap_dir(&golden, &golden_new, &golden_old)?;
    let index_path = golden_index_path(git_common_dir, cache_root);
    write_index_file(&index_path, &clone.files)?;
    let meta = CowGoldenMeta {
        commit: head_commit(runner, project),
        unity_version: read_unity_version(project),
        source: Some(project.display().to_string()),
        created_at: Some(aidp_util::time::iso_millis(chrono::Utc::now())),
        files: clone.files.len() as u64,
        bytes: clone.files.iter().map(|(bytes, _)| bytes).sum(),
    };
    fs::write(&golden_meta_path, format_golden_meta(&meta))?;
    Ok(CowSeedReport {
        ok: true,
        project: project.to_path_buf(),
        golden_root: golden,
        files_copied: clone.files.len(),
        sampled_files: clone.sampled,
        max_refcount: clone.max_refcount,
        refs_headroom: refs_headroom(clone.max_refcount),
        meta,
    })
}

/// Hydrates a worktree's `Library/` from the golden cache with mandatory refcount verification.
pub fn hydrate(
    runner: &dyn ProcessRunner,
    worktree: &Path,
    git_common_dir: &Path,
    cache_root: Option<&Path>,
    force: bool,
) -> Result<CowHydrateReport, UnityError> {
    if !is_unity_project(worktree) {
        return Err(UnityError::CowRefused {
            reason: format!("not a unity project: {}", worktree.display()),
        });
    }
    let golden = golden_root(git_common_dir, cache_root);
    let library = worktree.join(LIBRARY_DIR);
    if library.exists() && !force {
        return Ok(CowHydrateReport {
            ok: true,
            action: CowHydrateAction::Kept,
            worktree: worktree.to_path_buf(),
            golden_root: golden,
            files_copied: 0,
            sampled_files: 0,
            max_refcount: 0,
            refs_headroom: REFS_MAX,
            marker: None,
        });
    }
    if !golden.join(GOLDEN_META_FILE).is_file() {
        return Err(UnityError::CowRefused {
            reason: format!("golden cache missing: {}", golden.display()),
        });
    }
    if library.exists() && check_editor_interlock(worktree) == CowInterlockStatus::Busy {
        return Err(UnityError::CowRefused {
            reason: "unity editor lock is active".to_string(),
        });
    }
    let staged = worktree.join(LIBRARY_NEW_DIR);
    let backup = worktree.join(LIBRARY_OLD_DIR);
    if staged.exists() {
        fs::remove_dir_all(&staged)?;
    }
    fs::create_dir_all(&staged)?;
    let exclude_files = [GOLDEN_META_FILE];
    let stdout = run_robocopy_clone(runner, &golden, &staged, &[], &exclude_files)?;
    let clone = verify_clone(runner, &stdout)?;
    let max_refcount = clone.max_refcount;
    swap_dir(&library, &staged, &backup)?;
    let marker = worktree.join(HYDRATION_MARKER);
    let marker_content = format!(
        "golden={}\nhydrated_at={}\nmax_refcount={max_refcount}\n",
        golden.display(),
        aidp_util::time::iso_millis(chrono::Utc::now())
    );
    fs::write(&marker, marker_content)?;
    Ok(CowHydrateReport {
        ok: true,
        action: CowHydrateAction::Hydrated,
        worktree: worktree.to_path_buf(),
        golden_root: golden,
        files_copied: clone.files.len(),
        sampled_files: clone.sampled,
        max_refcount,
        refs_headroom: refs_headroom(max_refcount),
        marker: Some(marker),
    })
}

#[cfg(test)]
#[path = "../tests/unit/cow_tests.rs"]
mod tests;
