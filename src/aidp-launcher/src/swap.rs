//! File swaps of an update: current -> `.old`, new copied in, undo on failure. No process logic.

use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const OLD_SUFFIX: &str = ".old";
pub const NEW_SUFFIX: &str = ".new";
const COMPARE_BLOCK: usize = 64 * 1024;
/// Windows refuses to rename a folder while any handle is open inside it (scanner, reader in
/// flight, file watcher): such a lock is transient, so a rename is retried for a bounded time.
const RENAME_ATTEMPTS: u32 = 40;
const RENAME_STEP: Duration = Duration::from_millis(if cfg!(test) { 50 } else { 250 });

/// How to put one swapped path back as it was.
#[derive(Debug)]
pub struct Undo {
    target: PathBuf,
    old: Option<PathBuf>,
}

pub fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

fn remove_any(path: &Path) -> io::Result<()> {
    let result = if path.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    };
    match result {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Same error kind, with the operation and the paths in the message.
fn context(error: io::Error, what: &str, paths: &[&Path]) -> io::Error {
    let paths: Vec<String> = paths.iter().map(|p| p.display().to_string()).collect();
    io::Error::new(
        error.kind(),
        format!("{what} {}: {error}", paths.join(" -> ")),
    )
}

fn rename_with(from: &Path, to: &Path, attempts: u32, step: Duration) -> io::Result<()> {
    let mut tried = 1;
    loop {
        match fs::rename(from, to) {
            Err(error) if error.kind() == io::ErrorKind::PermissionDenied && tried < attempts => {
                tried += 1;
                thread::sleep(step);
            }
            result => return result.map_err(|error| context(error, "rename", &[from, to])),
        }
    }
}

fn rename_retry(from: &Path, to: &Path) -> io::Result<()> {
    rename_with(from, to, RENAME_ATTEMPTS, RENAME_STEP)
}

/// Removes the leftover `<path>.old` (and the `.old.<stamp>` ones); false when one stays (in use).
pub fn clean_old(path: &Path) -> bool {
    let mut clean = remove_any(&with_suffix(path, OLD_SUFFIX)).is_ok();
    let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
        return clean;
    };
    let prefix = format!("{}{OLD_SUFFIX}.", name.to_string_lossy());
    for entry in fs::read_dir(parent).into_iter().flatten().flatten() {
        if entry.file_name().to_string_lossy().starts_with(&prefix) {
            clean &= remove_any(&entry.path()).is_ok();
        }
    }
    clean
}

/// Clears the `.old` slot. One still in use (the image of a running process, a locked folder)
/// is renamed to `.old.<stamp>`: renaming is allowed where deleting is not.
fn free_old(old: &Path) -> io::Result<()> {
    free_slot(old, remove_any)
}

fn free_slot(old: &Path, remove: fn(&Path) -> io::Result<()>) -> io::Result<()> {
    let Err(error) = remove(old) else {
        return Ok(());
    };
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    let aside = with_suffix(old, &format!(".{stamp}"));
    rename_retry(old, &aside).map_err(|_| context(error, "remove", &[old]))
}

/// True when `target` is missing or its bytes differ from `source`.
pub fn file_differs(source: &Path, target: &Path) -> bool {
    !matches!(same_bytes(source, target), Ok(true))
}

/// Sizes first, then one block of each at a time: executables are never held whole in memory.
fn same_bytes(source: &Path, target: &Path) -> io::Result<bool> {
    let (mut source, mut target) = (fs::File::open(source)?, fs::File::open(target)?);
    let mut left = source.metadata()?.len();
    if target.metadata()?.len() != left {
        return Ok(false);
    }
    let (mut ours, mut theirs) = (vec![0; COMPARE_BLOCK], vec![0; COMPARE_BLOCK]);
    while left > 0 {
        let size = left.min(COMPARE_BLOCK as u64) as usize;
        source.read_exact(&mut ours[..size])?;
        target.read_exact(&mut theirs[..size])?;
        if ours[..size] != theirs[..size] {
            return Ok(false);
        }
        left -= size as u64;
    }
    Ok(true)
}

fn list_files(root: &Path) -> io::Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(&dir)? {
            let path = entry?.path();
            if path.is_dir() {
                pending.push(path);
            } else if let Ok(relative) = path.strip_prefix(root) {
                found.push(relative.to_path_buf());
            }
        }
    }
    found.sort();
    Ok(found)
}

/// True when `target` is missing or its files differ from those of `source`.
pub fn dir_differs(source: &Path, target: &Path) -> bool {
    let (Ok(wanted), Ok(present)) = (list_files(source), list_files(target)) else {
        return true;
    };
    wanted != present
        || wanted
            .iter()
            .any(|relative| file_differs(&source.join(relative), &target.join(relative)))
}

fn copy_dir(source: &Path, target: &Path) -> io::Result<()> {
    for relative in list_files(source)? {
        let to = target.join(&relative);
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::copy(source.join(&relative), to)?;
    }
    fs::create_dir_all(target)
}

/// Replaces `target` by `source`; the previous file stays as `<target>.old`. `None`: identical, untouched.
pub fn swap_file(source: &Path, target: &Path) -> io::Result<Option<Undo>> {
    if !file_differs(source, target) {
        return Ok(None);
    }
    replace_file(source, target).map(Some)
}

/// `swap_file` for a caller that already knows the two differ.
pub fn replace_file(source: &Path, target: &Path) -> io::Result<Undo> {
    clean_old(target);
    let old = with_suffix(target, OLD_SUFFIX);
    free_old(&old)?;
    let had_target = target.exists();
    if had_target {
        rename_retry(target, &old)?;
    }
    if let Err(error) = fs::copy(source, target) {
        let _ = remove_any(target);
        if had_target {
            let _ = fs::rename(&old, target);
        }
        return Err(context(error, "copy", &[source, target]));
    }
    Ok(Undo {
        target: target.to_path_buf(),
        old: had_target.then_some(old),
    })
}

/// Replaces `target` by a copy of `source` (caller checks `dir_differs`), built aside as `.new` then
/// renamed in: never half-copied; the previous one stays as `<target>.old`.
pub fn swap_dir(source: &Path, target: &Path) -> io::Result<Undo> {
    let (fresh, old) = (
        with_suffix(target, NEW_SUFFIX),
        with_suffix(target, OLD_SUFFIX),
    );
    remove_any(&fresh).map_err(|error| context(error, "remove", &[&fresh]))?;
    if let Err(error) = copy_dir(source, &fresh) {
        let _ = remove_any(&fresh);
        return Err(context(error, "copy", &[source, &fresh]));
    }
    clean_old(target);
    free_old(&old)?;
    let had_target = target.exists();
    let mut restored = true;
    let installed = (|| {
        if had_target {
            rename_retry(target, &old)?;
        }
        rename_retry(&fresh, target).inspect_err(|_| {
            if had_target {
                restored = rename_retry(&old, target).is_ok();
            }
        })
    })();
    if let Err(error) = installed {
        let _ = remove_any(&fresh);
        if !restored {
            return Err(io::Error::new(
                error.kind(),
                format!(
                    "{error}; dossier d'origine NON restauré, sauvegarde : {}",
                    old.display()
                ),
            ));
        }
        return Err(error);
    }
    Ok(Undo {
        target: target.to_path_buf(),
        old: had_target.then_some(old),
    })
}

impl Undo {
    /// Puts the previous file or folder back.
    pub fn apply(&self) -> io::Result<()> {
        remove_any(&self.target)?;
        match &self.old {
            Some(old) => rename_retry(old, &self.target).map_err(|error| {
                io::Error::new(
                    error.kind(),
                    format!("{error}; sauvegarde conservée : {}", old.display()),
                )
            }),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    static NEXT: AtomicU32 = AtomicU32::new(0);

    fn scratch() -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "aidp-swap-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn put(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn read(path: &Path) -> String {
        fs::read_to_string(path).unwrap()
    }

    #[test]
    fn swap_file_keeps_the_previous_as_old_and_undo_restores_it() {
        let dir = scratch();
        let (source, target) = (dir.join("new.exe"), dir.join("aidp.exe"));
        put(&source, "v2");
        put(&target, "v1");
        put(&with_suffix(&target, OLD_SUFFIX), "stale");
        let undo = swap_file(&source, &target).unwrap().unwrap();
        assert_eq!(read(&target), "v2");
        assert_eq!(read(&with_suffix(&target, OLD_SUFFIX)), "v1");
        undo.apply().unwrap();
        assert_eq!(read(&target), "v1");
        assert!(!with_suffix(&target, OLD_SUFFIX).exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_locked_old_is_set_aside_and_cleaned_later() {
        let dir = scratch();
        let target = dir.join("aidp.exe");
        let old = with_suffix(&target, OLD_SUFFIX);
        put(&old, "running");
        free_slot(&old, |_| Err(io::ErrorKind::PermissionDenied.into())).unwrap();
        assert!(!old.exists());
        let aside: Vec<_> = fs::read_dir(&dir).unwrap().flatten().collect();
        assert_eq!(aside.len(), 1);
        assert!(aside[0]
            .file_name()
            .to_string_lossy()
            .starts_with("aidp.exe.old."));
        assert_eq!(read(&aside[0].path()), "running");
        clean_old(&target);
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);
        fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn swap_dir_waits_for_a_transient_lock_then_names_the_path_when_it_persists() {
        let dir = scratch();
        let (source, target) = (dir.join("src"), dir.join("dist"));
        put(&source.join("a.js"), "v2");
        put(&target.join("a.js"), "v1");
        let held = fs::File::open(target.join("a.js")).unwrap();
        let release = thread::spawn(move || {
            thread::sleep(Duration::from_millis(300));
            drop(held);
        });
        swap_dir(&source, &target).unwrap();
        release.join().unwrap();
        assert_eq!(read(&target.join("a.js")), "v2");
        let held = fs::File::open(target.join("a.js")).unwrap();
        let error = rename_with(
            &target,
            &with_suffix(&target, OLD_SUFFIX),
            3,
            Duration::from_millis(10),
        )
        .unwrap_err();
        assert!(error.to_string().starts_with("rename "), "{error}");
        assert!(error.to_string().contains("dist -> "), "{error}");
        drop(held);
        fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn swap_dir_removes_the_new_folder_when_the_rename_fails() {
        let dir = scratch();
        let (source, target) = (dir.join("src"), dir.join("dist"));
        put(&source.join("a.js"), "v2");
        put(&target.join("a.js"), "v1");
        let held = fs::File::open(target.join("a.js")).unwrap();
        assert!(swap_dir(&source, &target).is_err());
        drop(held);
        assert!(!with_suffix(&target, NEW_SUFFIX).exists());
        assert_eq!(read(&target.join("a.js")), "v1");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn files_are_compared_by_size_then_block_by_block() {
        let dir = scratch();
        let (source, target) = (dir.join("a"), dir.join("b"));
        let mut bytes = vec![7u8; COMPARE_BLOCK + 10];
        fs::write(&source, &bytes).unwrap();
        assert!(file_differs(&source, &target));
        fs::write(&target, &bytes).unwrap();
        assert!(!file_differs(&source, &target));
        *bytes.last_mut().unwrap() = 8;
        fs::write(&target, &bytes).unwrap();
        assert!(file_differs(&source, &target));
        bytes.pop();
        fs::write(&target, &bytes).unwrap();
        assert!(file_differs(&source, &target));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn swap_file_skips_an_identical_file() {
        let dir = scratch();
        let (source, target) = (dir.join("new.exe"), dir.join("aidp.exe"));
        put(&source, "same");
        put(&target, "same");
        assert!(swap_file(&source, &target).unwrap().is_none());
        assert!(!with_suffix(&target, OLD_SUFFIX).exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn swap_file_with_a_missing_source_leaves_the_target_intact() {
        let dir = scratch();
        let target = dir.join("aidp.exe");
        put(&target, "v1");
        assert!(swap_file(&dir.join("absent.exe"), &target).is_err());
        assert_eq!(read(&target), "v1");
        assert!(!with_suffix(&target, OLD_SUFFIX).exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn swap_file_creates_a_missing_target_and_undo_removes_it() {
        let dir = scratch();
        let (source, target) = (dir.join("new.exe"), dir.join("aidp.exe"));
        put(&source, "v2");
        let undo = swap_file(&source, &target).unwrap().unwrap();
        assert_eq!(read(&target), "v2");
        undo.apply().unwrap();
        assert!(!target.exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn swap_dir_replaces_the_content_without_leftovers_and_undo_restores_it() {
        let dir = scratch();
        let (source, target) = (dir.join("pkg"), dir.join("dist"));
        put(&source.join("index.html"), "new");
        put(&source.join("assets/app.js"), "js2");
        put(&target.join("index.html"), "old");
        put(&target.join("gone.txt"), "stale");
        let undo = swap_dir(&source, &target).unwrap();
        assert_eq!(read(&target.join("index.html")), "new");
        assert_eq!(read(&target.join("assets/app.js")), "js2");
        assert!(!target.join("gone.txt").exists());
        assert!(!with_suffix(&target, NEW_SUFFIX).exists());
        undo.apply().unwrap();
        assert_eq!(read(&target.join("index.html")), "old");
        assert!(target.join("gone.txt").exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn an_identical_folder_does_not_differ() {
        let dir = scratch();
        let (source, target) = (dir.join("pkg"), dir.join("dist"));
        put(&source.join("index.html"), "same");
        put(&target.join("index.html"), "same");
        assert!(!dir_differs(&source, &target));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn swap_dir_with_a_missing_source_leaves_the_target_intact() {
        let dir = scratch();
        let target = dir.join("dist");
        put(&target.join("index.html"), "old");
        assert!(swap_dir(&dir.join("absent"), &target).is_err());
        assert_eq!(read(&target.join("index.html")), "old");
        assert!(!with_suffix(&target, NEW_SUFFIX).exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn clean_old_removes_files_and_folders() {
        let dir = scratch();
        let (file, folder) = (dir.join("a.exe"), dir.join("dist"));
        put(&with_suffix(&file, OLD_SUFFIX), "x");
        put(&with_suffix(&folder, OLD_SUFFIX).join("f"), "x");
        clean_old(&file);
        clean_old(&folder);
        assert!(!with_suffix(&file, OLD_SUFFIX).exists());
        assert!(!with_suffix(&folder, OLD_SUFFIX).exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn the_swap_succeeds_while_no_node_watcher_runs_on_the_parent() {
        let dir = scratch();
        let (source, target) = (dir.join("src"), dir.join("dist"));
        put(&source.join("a.js"), "v2");
        put(&target.join("a.js"), "v1");
        let script = format!(
            "require('fs').watch({:?},{{recursive:true}});setInterval(()=>{{}},1e6)",
            dir.display().to_string()
        );
        let Ok(mut node) = std::process::Command::new("node")
            .args(["-e", &script])
            .spawn()
        else {
            return; // node absent: skipped
        };
        thread::sleep(Duration::from_millis(1500));
        let blocked = rename_with(
            &target,
            &with_suffix(&target, OLD_SUFFIX),
            3,
            Duration::from_millis(10),
        );
        let _ = node.kill();
        let _ = node.wait();
        if blocked.is_ok() {
            fs::rename(with_suffix(&target, OLD_SUFFIX), &target).unwrap();
        }
        swap_dir(&source, &target).unwrap();
        assert_eq!(read(&target.join("a.js")), "v2");
        fs::remove_dir_all(dir).unwrap();
    }
}
